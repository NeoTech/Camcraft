//! DXF sketch resolution and validation for `PlasmaProfile` (#1870).
//!
//! Resolves `SrcRef::Entity` and `SrcRef::Selection` (`SketchChain` /
//! `SketchLayer`) against DXF sketch entities without requiring a 3D solid,
//! enforcing plasma centerline-only rules on open chains and translating
//! DXF nesting / per-chain `ChainOverride` rows into `ContourOverride`.
//!
//! Provenance: the AutoCAD DXF Reference (public entity and layer
//! structure) for the chain and layer picks, and the plasma rules of
//! `camcraft_motion::plasma` (LinuxCNC Plasma Primer, Hypertherm guidance)
//! for the open-chain refusals; our own words and code.

use flecs_ecs::prelude::World;

use crate::cl::ContourRole;
use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::{GenError, Side};
use crate::plasma::ContourOverride;

use super::contour_sketch::ResolvedSketchChain;
use super::contour_sketch_pick::collect_chains;
use super::{OpParams, PlasmaComp, SrcRef, dxf_way_out};

const SKETCH_CHORD_TOL: f64 = 0.01;

pub(super) struct SketchPlasmaPlan {
    pub(super) items: Vec<ResolvedSketchChain>,
    pub(super) loops: Vec<Loop>,
    pub(super) loop_overrides: Vec<ContourOverride>,
    pub(super) chains: Vec<Vec<Point2>>,
    pub(super) notes: Vec<String>,
    /// #10294: closed contours of the same drawings that are not picked.
    pub(super) others: Vec<super::contour_sketch_clear::Unpicked>,
}

impl SketchPlasmaPlan {
    pub(super) fn region(&self) -> Result<Option<Region>, GenError> {
        if self.loops.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Region::new(self.loops.clone())?))
        }
    }

    pub(super) fn open_chains(&self) -> Vec<Vec<Point2>> {
        self.chains.clone()
    }
}

/// True when `params` is a `PlasmaProfile` and `src` names at least one DXF sketch profile.
#[must_use]
pub(crate) fn is_sketch_plasma(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    matches!(params, OpParams::PlasmaProfile(_)) && !crate::sketch_model::source_profiles(world, src).is_empty()
}

pub(super) fn resolve_plan(
    world: &World,
    src: &SrcRef,
    params: &OpParams,
) -> Result<SketchPlasmaPlan, GenError> {
    let OpParams::PlasmaProfile(op) = params else {
        return Err(GenError::Invalid("not a Plasma Profile operation".into()));
    };
    super::contour_chain_rows::generation_check(world, src, params)?;
    super::dxf_outline::refuse_broken_outline(world, src, super::dxf_outline::Cut::Plasma)?;
    let items = collect_chains(world, src, SKETCH_CHORD_TOL, Side::Auto, true, &op.chain_overrides)?;

    let mut loops = Vec::new();
    let mut loop_overrides = Vec::new();
    let mut chains = Vec::new();
    let mut outer = 0usize;
    let mut inner = 0usize;
    let mut open = 0usize;
    let mut open_reversed = 0usize;

    for item in &items {
        if item.closed {
            loops.push(Loop::new(item.pts.clone())?);
            let role = match item.eff_side {
                Some(Side::Inside) => {
                    inner += 1;
                    Some(ContourRole::Inner)
                }
                Some(Side::Outside) => {
                    outer += 1;
                    Some(ContourRole::Outer)
                }
                _ => {
                    outer += 1;
                    None
                }
            };
            loop_overrides.push(ContourOverride { role, reverse: item.reverse });
        } else {
            let mut pts = item.pts.clone();
            if item.reverse {
                pts.reverse();
                open_reversed += 1;
            }
            chains.push(pts);
            open += 1;
        }
    }

    let mut notes = Vec::new();
    if outer + inner + open > 0 {
        notes.push(format!(
            "DXF sketch plasma: {outer} outside, {inner} inside, {open} open centerline"
        ));
    }
    if open_reversed > 0 {
        notes.push(format!(
            "plasma: {open_reversed} open sketch chain(s) reverse direction by per-chain override"
        ));
    }
    let others = super::contour_sketch_clear::unpicked(world, &items, SKETCH_CHORD_TOL)?;
    Ok(SketchPlasmaPlan {
        items,
        loops,
        loop_overrides,
        chains,
        notes,
        others,
    })
}

pub(super) fn validate_plan(plan: &SketchPlasmaPlan, control_comp: bool) -> Result<(), GenError> {
    for item in &plan.items {
        if let Some(why) = &item.open_side_err {
            return Err(GenError::Invalid(why.clone()));
        }
        if let Some(side) = item.open_side {
            return Err(GenError::Invalid(format!(
                "plasma profile: {} is an open sketch chain - {} side compensation is not allowed on open chains (open chains cut on their centerline only); clear the side override",
                item.label,
                side.word()
            )));
        }
        if !item.closed && control_comp {
            return Err(GenError::Invalid(format!(
                "plasma profile: control compensation (G41/G42) does not ride open sketch chain {} - choose In computer",
                item.label
            )));
        }
        if item.closed
            && item.eff_side.is_none()
            && let Some(why) = &item.auto_role_err
        {
            return Err(GenError::Invalid(
                why.replace(dxf_way_out::CONTOUR, dxf_way_out::PLASMA)
                    .replace(dxf_way_out::HATCH, dxf_way_out::HATCH_PLASMA)
                    .replace(dxf_way_out::CROSSING, dxf_way_out::CROSSING_PLASMA),
            ));
        }
    }
    Ok(())
}

/// #10294: refuse a picked small hole that encloses an unpicked closed contour
/// of the same drawing, since Plasma's small-hole rule pierces at the hole's
/// centre and cuts straight out to the wall.
pub(super) fn check_small_hole_islands(
    plan: &SketchPlasmaPlan,
    p: &crate::plasma::PlasmaParams,
) -> Result<(), GenError> {
    if plan.others.is_empty() {
        return Ok(());
    }
    for item in plan.items.iter().filter(|i| i.closed && i.eff_side == Some(Side::Inside)) {
        let Ok(hole) = Region::new(vec![Loop::new(item.pts.clone())?]) else { continue };
        let area = hole.area().abs();
        let eq_d = 2.0 * (area / std::f64::consts::PI).sqrt();
        if eq_d >= p.small_hole_dia && eq_d >= crate::plasma::SMALL_HOLE_THICKNESS * p.thickness {
            continue;
        }
        for u in plan.others.iter().filter(|u| u.entity == item.entity) {
            let Ok(u_reg) = Loop::new(u.pts.clone()).and_then(|l| Region::new(vec![l])) else { continue };
            if u_reg.area().abs() < area && !hole.intersect(&u_reg)?.is_empty() {
                return Err(GenError::Invalid(format!(
                    "plasma profile: {} is a small hole that contains unpicked contour {} - \
                     the torch pierces at the centre of a small hole and cuts straight to its edge; \
                     pick {} as well",
                    item.label, u.label, u.label
                )));
            }
        }
    }
    Ok(())
}

/// #10294: salt a saved Plasma Profile cache when a picked closed Inside chain
/// contains an unpicked closed contour of the same drawing, so a pre-fix path
/// piercing through the island reads `Stale` and does not post.
pub(super) fn stamp_island(
    world: &World,
    src: &SrcRef,
    params: &OpParams,
    hash: &mut std::hash::DefaultHasher,
) {
    use std::hash::Hasher;
    if !is_sketch_plasma(world, src, params) {
        return;
    }
    let Ok(plan) = resolve_plan(world, src, params) else { return };
    if plan.others.is_empty() {
        return;
    }
    for item in plan.items.iter().filter(|i| i.closed && i.eff_side == Some(Side::Inside)) {
        let Ok(hole) = Loop::new(item.pts.clone()).and_then(|l| Region::new(vec![l])) else { continue };
        let area = hole.area().abs();
        if plan.others.iter().filter(|u| u.entity == item.entity).any(|u| {
            let Ok(u_reg) = Loop::new(u.pts.clone()).and_then(|l| Region::new(vec![l])) else { return false };
            u_reg.area().abs() < area && hole.intersect(&u_reg).is_ok_and(|r| !r.is_empty())
        }) {
            hash.write(b"plasma-small-hole-island-10294");
            return;
        }
    }
}

/// Summary notes + early-door refusal for UI property pages (`selection_memo`).
pub(super) fn account(
    world: &World,
    src: &SrcRef,
    params: &OpParams,
) -> (Vec<String>, Option<String>, Option<bool>) {
    match resolve_plan(world, src, params) {
        Ok(plan) => {
            let control = matches!(params, OpParams::PlasmaProfile(op) if op.comp == PlasmaComp::Control);
            let refusal = validate_plan(&plan, control).err().map(|e| match e {
                GenError::Invalid(s) | GenError::Empty(s) => s,
                other => other.to_string(),
            });
            (plan.notes, refusal, None)
        }
        Err(err) => {
            let msg = match err {
                GenError::Invalid(s) | GenError::Empty(s) => s,
                other => other.to_string(),
            };
            (Vec::new(), Some(msg), None)
        }
    }
}
