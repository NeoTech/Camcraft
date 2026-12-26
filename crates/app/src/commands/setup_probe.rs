//! `SetSetupProbeWorkOffset` (#6645): toggle a setup's "Probe work offset"
//! step. Enabling creates a `Probe` operation as the first operation of that
//! setup with `set_wcs` matching the setup's work offset; disabling removes it.
//! Both directions are a single undoable command.
//!
//! Provenance: our own setup command creating a stock-top face `Probe`
//! operation (`OpParams::Probe`); G54..G59 work-offset semantics per
//! RS-274 / ISO 6983.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::operation::{CreateOperation, DeleteOperation};
use crate::commands::{Command, CommandError};
use crate::model;
use crate::cl::Toolpath;
use crate::operation::{Height, HeightReference, OpParams, ResolvedHeights, SrcRef, resolve_params};
use crate::probing::{ProbeDir, ProbeMode};
use crate::schema::{Operation, OperationMeta};
use crate::{setup, setup_stock};
use crate::tools::ToolKind;

enum Action {
    Add {
        create: Box<CreateOperation>,
        op_name: String,
        prev_positions: Vec<(String, Option<u32>)>,
    },
    Remove {
        delete: Box<DeleteOperation>,
    },
}

/// Add or remove a setup's leading Probe work-offset operation in one undo step.
pub struct SetSetupProbeWorkOffset {
    setup: String,
    action: Action,
}

impl std::fmt::Debug for SetSetupProbeWorkOffset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetSetupProbeWorkOffset")
            .field("setup", &self.setup)
            .finish_non_exhaustive()
    }
}

/// Return the setup's leading work-offset probe created by this command, if any.
/// User-created `Probe` operations (`setup_work_offset_probe == false`) are ignored.
pub(crate) fn find_setup_probe(world: &World, setup_name: &str) -> Option<String> {
    setup::operation_order(world).into_iter().find_map(|(name, e)| {
        if !model::operation_meta_of(world, &e).setup_work_offset_probe {
            return None;
        }
        model::operation_of(world, &e)
            .filter(|op| {
                setup::belongs(world, op.setup.as_deref(), setup_name)
                    && matches!(op.params, OpParams::Probe { .. })
            })
            .map(|_| name)
    })
}

fn first_probe_tool(world: &World) -> Option<String> {
    model::named_entities(world).into_iter().find_map(|(name, e)| {
        model::tool_of(world, &e)
            .filter(|t| t.kind == ToolKind::Probe)
            .map(|_| name)
    })
}

/// Target on the real stock surface at the stock centre (#6645): X and Y
/// sit at the bounding-box centre and Z is the highest stock facet hit by
/// a vertical ray straight down at that point (strictly above `min.z`).
/// Returns `(target, stock_max_z)`.
///
/// #8755: the stock is the one that the setup stands on
/// (`setup_stock::effective_stock_facets`), as its heights and its stamp read
/// it. A setup that takes what the one before it leaves can hold an old copy
/// of the block, and that is no stock on the machine.
pub(crate) fn stock_surface_target(
    world: &World,
    setup: Option<&str>,
) -> Result<([f64; 3], f64), String> {
    let missing = || {
        let refused = setup_stock::uses_carried_stock(world, setup).then(|| setup_stock::carry_refusal_for(world, setup)).flatten();
        refused.unwrap_or_else(|| "no stock: set up stock first".to_owned())
    };
    let stock_box = setup_stock::effective_stock_aabb(world, setup).ok_or_else(missing)?;
    let tris = setup_stock::effective_stock_facets(world, setup).ok_or_else(missing)?;
    let cx = 0.5 * (stock_box.min.x + stock_box.max.x);
    let cy = 0.5 * (stock_box.min.y + stock_box.max.y);
    let hit = crate::pick::soup_hit(&tris, [cx, cy, stock_box.max.z + 1.0], [0.0, 0.0, -1.0])
        .map(|(_, p)| p[2])
        .filter(|z| z.is_finite() && *z > stock_box.min.z + 1e-9)
        .ok_or_else(|| {
            format!("stock has no solid top surface at probe center ({cx:.2}, {cy:.2})")
        })?;
    Ok(([cx, cy, hit], stock_box.max.z))
}

/// The margin of the setup probe over the stock that it touches, mm.
pub(crate) const OVER_STOCK: f64 = 25.0;

/// The clearance that `params` state for the setup probe `name`, before the stock
/// raises it; `None` when it does not resolve.
pub(crate) fn user_clearance(world: &World, name: &str, setup: Option<&str>, params: &OpParams) -> Option<f64> {
    let src = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).map(|op| op.src);
    resolve_params(world, setup, src.as_ref(), params).ok().map(|h| h.clearance)
}

/// Why the setup probe `op` is over the Z stroke, for the operator (#8908): `None`
/// when the stock did not raise it. `origin_z` is the zero of its work offset, and
/// `hi` the end of the stroke, as the program states Z.
pub(crate) fn raised_past_the_stroke(world: &World, entity: &Entity, op: &Operation, path: &Toolpath, origin_z: f64, hi: f64) -> Option<String> {
    let asked = resolve_params(world, op.setup.as_deref(), Some(&op.src), &op.params).ok()?.clearance;
    let goes = posted_heights(world, entity, op, path).ok()?.clearance;
    if goes <= asked || goes - origin_z <= hi {
        return None;
    }
    let own = setup_stock::effective_stock_aabb(world, op.setup.as_deref())?.max.z;
    let way = if own + OVER_STOCK - origin_z <= hi && goes - OVER_STOCK - origin_z < hi {
        " - set its clearance over that stock and in the stroke"
    } else {
        ""
    };
    Some(format!("the stock in its setup stands to Z{:.3} and the probe goes {OVER_STOCK:.0} over it, but the Z stroke ends at {hi:.3}{way}", goes - OVER_STOCK - origin_z))
}

/// The heights that the post states for `op`. The setup probe starts over all the
/// stock that stands in its setup (#8908), which can be over its own clearance, and
/// a post goes down to the stated clearance, then across at it. So the clearance is
/// the start of its path.
///
/// # Errors
/// A height that does not resolve.
pub(crate) fn posted_heights(world: &World, entity: &Entity, op: &Operation, path: &Toolpath) -> Result<ResolvedHeights, String> {
    let mut heights = resolve_params(world, op.setup.as_deref(), Some(&op.src), &op.params)?;
    if model::operation_meta_of(world, entity).setup_work_offset_probe && matches!(op.params, OpParams::Probe { .. }) {
        let start = path.start().map(|p| p.z).filter(|z| z.is_finite());
        heights.clearance = start.map_or(heights.clearance, |z| z.max(heights.clearance));
    }
    Ok(heights)
}

fn next_probe_name(world: &World) -> String {
    (1..100_000)
        .map(|n| format!("ProbeWCS{n}"))
        .find(|n| crate::row_names::is_free(world, n))
        .unwrap_or_else(|| "ProbeWCS".to_owned())
}

impl SetSetupProbeWorkOffset {
    /// Build and execute `SetSetupProbeWorkOffset` in one call, keeping
    /// `history.execute(` outside the front-end boundary ratchet (#6886).
    pub fn run(
        world: &World,
        history: &mut crate::commands::History,
        setup_ctx: Option<&str>,
        enabled: bool,
    ) -> Result<String, CommandError> {
        let cmd = Self::new(world, setup_ctx, enabled)?;
        let setup_name = cmd.setup.clone();
        history.execute(world, cmd);
        Ok(setup_name)
    }

    pub fn new(world: &World, setup_ctx: Option<&str>, enabled: bool) -> Result<Self, CommandError> {
        let setup_name = setup::effective(world, setup_ctx)
            .ok_or_else(|| CommandError::Invalid("no setup in document".to_owned()))?;
        let existing = find_setup_probe(world, &setup_name);
        if enabled {
            if let Some(op) = existing {
                return Err(CommandError::Invalid(format!(
                    "setup '{setup_name}' already has a work-offset probe operation ('{op}')"
                )));
            }
            let tool = first_probe_tool(world).ok_or_else(|| {
                CommandError::Invalid("no probe tool in library - add a probe tool first".to_owned())
            })?;
            let slot = setup::work_offset(world, &setup_name).unwrap_or(0);
            if slot > 5 {
                return Err(CommandError::Invalid(
                    "the work offset to set must be one of G54..G59".to_owned(),
                ));
            }
            let set_wcs_slot = u8::try_from(slot).map_err(|_| {
                CommandError::Invalid("the work offset to set must be one of G54..G59".to_owned())
            })?;
            let (target, _) = stock_surface_target(world, Some(&setup_name))
                .map_err(CommandError::Invalid)?;
            let op_name = next_probe_name(world);
            let params = OpParams::Probe {
                clearance_z: Height::of(HeightReference::TopOfStock, OVER_STOCK),
                mode: ProbeMode::Face,
                dir: ProbeDir::ZNeg,
                dir_y: ProbeDir::YPos,
                target,
                radius: 10.0,
                size: [0.0, 0.0],
                approach: 5.0,
                overtravel: crate::operation::probe_op::default_overtravel(0.5),
                backoff: 1.0,
                fast_feed: 300.0,
                slow_feed: 30.0,
                depth: 3.0,
                inset: 5.0,
                set_wcs: Some(set_wcs_slot),
                tolerance: 0.5,
            };
            let create = Box::new(CreateOperation::for_setup(
                world,
                Some(&setup_name),
                &op_name,
                &tool,
                SrcRef::Stock,
                params,
            )?);
            let prev_positions = crate::program_entry::sequence(world)
                .into_iter()
                .filter_map(|(name, e)| {
                    let declared = crate::program_entry::declared_setup(world, &e);
                    let order = model::operation_meta_of(world, &e).order;
                    setup::belongs(world, declared.as_deref(), &setup_name)
                        .then_some((name, order))
                })
                .collect();
            Ok(Self {
                setup: setup_name,
                action: Action::Add { create, op_name, prev_positions },
            })
        } else {
            let op = existing.ok_or_else(|| {
                CommandError::Invalid(format!(
                    "setup '{setup_name}' has no work-offset probe operation"
                ))
            })?;
            let delete = Box::new(DeleteOperation::new(world, &op)?);
            Ok(Self {
                setup: setup_name,
                action: Action::Remove { delete },
            })
        }
    }

    /// Name of the setup this command modifies.
    #[must_use]
    pub fn setup(&self) -> &str {
        &self.setup
    }

    /// Whether `setup_ctx` currently has a setup-managed work-offset probe operation.
    #[must_use]
    pub fn is_enabled(world: &World, setup_ctx: Option<&str>) -> bool {
        setup::effective(world, setup_ctx)
            .and_then(|s| find_setup_probe(world, &s))
            .is_some()
    }
}

fn set_op_meta(world: &World, name: &str, pos: Option<u32>, setup_probe: Option<bool>) {
    let Some(e) = model::find_by_name(world, name) else {
        return;
    };
    let mut meta = model::operation_meta_of(world, &e);
    meta.order = pos;
    if let Some(flag) = setup_probe {
        meta.setup_work_offset_probe = flag;
    }
    e.entity_view(world).set::<OperationMeta>(meta);
}

impl Command for SetSetupProbeWorkOffset {
    fn apply(&self, world: &World) {
        match &self.action {
            Action::Add { create, op_name, prev_positions } => {
                create.apply(world);
                for (i, (name, _)) in prev_positions.iter().enumerate() {
                    set_op_meta(world, name, Some(u32::try_from(i + 1).unwrap_or(u32::MAX)), None);
                }
                set_op_meta(world, op_name, Some(0), Some(true));
            }
            Action::Remove { delete } => delete.apply(world),
        }
    }

    fn invert(&self, world: &World) {
        match &self.action {
            Action::Add { create, prev_positions, .. } => {
                create.invert(world);
                for (name, pos) in prev_positions {
                    set_op_meta(world, name, *pos, None);
                }
            }
            Action::Remove { delete } => delete.invert(world),
        }
    }
}
