//! Cross-drawing analytic nesting for DXF `Side::Auto` (#10512).
//!
//! When an operation references closed contours from two or more DXF profiles,
//! per-drawing `ClosedChain::nesting` misses containers in sibling drawings and
//! can cut a hole on its outside. This module transforms every closed chain of
//! every referenced profile into the shared setup XY frame analytically and runs
//! `geometry::sketch_chains::nest_loops` over all of them together.
//!
//! Provenance: original CamCraft glue over `sketch::world_pose`, `dxf_outline`,
//! `dxf_hatch` and `geometry::sketch_chains::nest_loops`; no vendor material.

use std::collections::{BTreeSet, HashMap};

use flecs_ecs::prelude::World;

use crate::geometry::drawing::Entity2D;
use crate::geometry::sketch_chains::{
    ChainId, CombinedNestError, LoopRole, MAX_JOIN_TOLERANCE, MIN_JOIN_TOLERANCE, nest_loops,
};
use crate::geo2d::Point2;
use crate::machining2d::{GenError, Side};
use crate::schema::Location;

use super::{ChainOverride, FeatureSel, GeoSel, OpParams, SrcRef, dxf_hatch, dxf_outline, dxf_way_out};

/// One resolved closed chain in the shared-frame nesting of multiple drawings.
#[derive(Clone, Debug)]
pub(super) struct CombinedRole {
    pub(super) role: LoopRole,
    /// Parent chain id if the immediate container belongs to the same drawing.
    pub(super) same_drawing_parent: Option<ChainId>,
}

type RoleVerdict = Result<CombinedRole, (String, &'static str)>;

/// Shared-frame nesting verdict and cross-drawing uncertainty across 2+ DXF profiles.
pub(super) struct CombinedNestMap {
    roles: HashMap<(String, ChainId), RoleVerdict>,
    /// First drawing-wide open/lost contour fault across all referenced drawings.
    unsure_outline: Option<String>,
    /// Profiles that carry skipped HATCH entities (name, first hatch layer).
    hatched_profiles: Vec<(String, String)>,
}

impl CombinedNestMap {
    /// Resolve the Auto role for `(entity, chain_id)`, or the reason and way out if unsure.
    pub(super) fn resolve(
        &self,
        world: &World,
        entity: &str,
        chain_id: ChainId,
    ) -> Result<CombinedRole, (String, &'static str)> {
        if let Some(why) = &self.unsure_outline {
            return Err((why.clone(), dxf_way_out::CONTOUR));
        }
        if let Some(why) = dxf_hatch::unsure_in(world, entity, chain_id) {
            return Err((why, dxf_way_out::HATCH));
        }
        if let Some((other, layer)) = self.hatched_profiles.iter().find(|(name, _)| name != entity) {
            return Err((
                format!(
                    "sibling DXF profile '{other}' has a HATCH on layer '{layer}' whose boundary may enclose this contour, and no contour in '{entity}' knows it."
                ),
                dxf_way_out::HATCH,
            ));
        }
        match self.roles.get(&(entity.to_owned(), chain_id)) {
            Some(verdict) => verdict.clone(),
            None => Err((
                format!("DXF profile '{entity}' chain could not be matched in the combined nesting."),
                dxf_way_out::CONTOUR,
            )),
        }
    }

    /// Natural `Side::Auto` side for UI descriptors; `None` whenever unsure or ambiguous.
    pub(super) fn auto_side(&self, world: &World, entity: &str, chain_id: ChainId) -> Option<Side> {
        self.resolve(world, entity, chain_id).ok().map(|r| match r.role {
            LoopRole::Outer => Side::Outside,
            LoopRole::Hole => Side::Inside,
        })
    }
}

/// Sorted, deduplicated profile names referenced by `src`.
/// (`sketch_model::source_profiles` uses `Vec::dedup`, which leaves non-consecutive repeats.)
pub(super) fn distinct_profiles(world: &World, src: &SrcRef) -> Vec<String> {
    let set: BTreeSet<String> = crate::sketch_model::source_profiles(world, src).into_iter().collect();
    set.into_iter().collect()
}

/// True when `src` references 2+ DXF profiles and `params` reads `Side::Auto` for a closed chain.
pub(super) fn has_multi_auto(world: &World, src: &SrcRef, params: &OpParams) -> bool {
    if distinct_profiles(world, src).len() < 2 {
        return false;
    }
    let rows: &[ChainOverride] = match params {
        OpParams::Contour { side: Side::Auto, chain_overrides, .. } => chain_overrides,
        OpParams::Chamfer2D { side: Side::Auto, .. } | OpParams::LaserProfile(_) => return true,
        OpParams::PlasmaProfile(op) => &op.chain_overrides,
        _ => return false,
    };
    let mut needs_auto = false;
    let _ = super::contour_sketch_pick::visit_src_chains(world, src, |entity, _, chain, _| {
        if chain.is_closed()
            && !rows.iter().any(|o| o.entity == entity && o.chain == chain.id() && o.side.is_some())
        {
            needs_auto = true;
        }
        Ok(())
    });
    needs_auto
}

fn flat_yaw(name: &str, pose: Location) -> Result<(f64, f64, f64, f64), GenError> {
    let [qx, qy, qz, qw] = pose.rot;
    if !(pose.pos.is_finite() && pose.rot.iter().all(|v| v.is_finite())) {
        return Err(GenError::Invalid(format!(
            "DXF profile '{name}' has a non-finite placement - cannot compare contours across drawings for Side Auto; set Side explicitly or fix the placement"
        )));
    }
    let norm = (qx * qx + qy * qy + qz * qz + qw * qw).sqrt();
    if (norm - 1.0).abs() > 1e-9 || qx.abs() > 1e-9 || qy.abs() > 1e-9 {
        return Err(GenError::Invalid(format!(
            "DXF profile '{name}' is tilted out of the XY plane - cannot compare contours across drawings for Side Auto; set Side explicitly or place the drawings flat on the stock"
        )));
    }
    Ok((pose.pos.x, pose.pos.y, pose.pos.z, 2.0 * qz.atan2(qw)))
}

fn transform_entity(name: &str, entity: &Entity2D, tx: f64, ty: f64, s: f64, c: f64, yaw: f64) -> Result<Entity2D, GenError> {
    let map = |p: Point2| Point2::new(tx + p.x * c - p.y * s, ty + p.x * s + p.y * c);
    let out = match *entity {
        Entity2D::Line { start, end } => Entity2D::Line { start: map(start), end: map(end) },
        Entity2D::Arc { center, radius, start_angle, sweep_angle } => Entity2D::Arc {
            center: map(center),
            radius,
            start_angle: start_angle + yaw,
            sweep_angle,
        },
        Entity2D::Circle { center, radius } => Entity2D::Circle { center: map(center), radius },
    };
    let finite = match out {
        Entity2D::Line { start, end } => start.x.is_finite() && start.y.is_finite() && end.x.is_finite() && end.y.is_finite(),
        Entity2D::Arc { center, radius, start_angle, sweep_angle } => {
            center.x.is_finite() && center.y.is_finite() && radius.is_finite() && start_angle.is_finite() && sweep_angle.is_finite()
        }
        Entity2D::Circle { center, radius } => center.x.is_finite() && center.y.is_finite() && radius.is_finite(),
    };
    if !finite {
        return Err(GenError::Invalid(format!(
            "DXF profile '{name}' transforms to non-finite coordinates - cannot compare contours across drawings for Side Auto"
        )));
    }
    Ok(out)
}

struct LoopEntry {
    entity: String,
    chain_id: ChainId,
    label: String,
}

/// Build the shared-frame nesting map when `src` references 2+ DXF profiles.
/// Returns `Ok(None)` when `src` names 0 or 1 profile (single-drawing fast path).
pub(super) fn for_src(world: &World, src: &SrcRef) -> Result<Option<CombinedNestMap>, GenError> {
    let profiles = distinct_profiles(world, src);
    if profiles.len() < 2 {
        return Ok(None);
    }
    let mut entries: Vec<LoopEntry> = Vec::new();
    let mut loops: Vec<Vec<Entity2D>> = Vec::new();
    let mut max_tol = MIN_JOIN_TOLERANCE;
    let mut common_z: Option<(String, f64)> = None;
    let mut unsure_outline: Option<String> = None;
    let mut hatched_profiles: Vec<(String, String)> = Vec::new();

    for name in &profiles {
        let Some((entity, sketch)) = crate::sketch::find(world, name) else {
            return Err(GenError::Invalid(format!("no DXF profile named '{name}'")));
        };
        let Some(pose) = crate::sketch::world_pose(world, &entity) else {
            return Err(GenError::Invalid(format!(
                "DXF profile '{name}' has no stock to lie on - set up stock first"
            )));
        };
        let (tx, ty, tz, yaw) = flat_yaw(name, pose)?;
        match &common_z {
            Some((first, z0)) if (tz - z0).abs() > 1e-6 => {
                return Err(GenError::Invalid(format!(
                    "DXF profiles '{first}' (Z{z0:.3}) and '{name}' (Z{tz:.3}) do not lie in the same plane - cannot compare contours across drawings for Side Auto; set Side explicitly or move them onto one plane"
                )));
            }
            None => common_z = Some((name.clone(), tz)),
            Some(_) => {}
        }
        let (s, c) = yaw.sin_cos();
        max_tol = max_tol.max(sketch.data.join_tolerance());
        if unsure_outline.is_none()
            && let Some(why) = dxf_outline::unsure_role(&sketch.data)
        {
            unsure_outline = Some(format!("in DXF profile '{name}', {why}"));
        }
        if let Some(first_hatch) = sketch.data.summary().hatches.first() {
            hatched_profiles.push((name.clone(), first_hatch.layer.clone()));
        }
        for chain in &sketch.data.chains().closed {
            let mut curves = Vec::with_capacity(chain.segments.len());
            for seg in &chain.segments {
                curves.push(transform_entity(name, &seg.curve, tx, ty, s, c, yaw)?);
            }
            let label = crate::pick::geo_label(
                world,
                &GeoSel {
                    entity: name.clone(),
                    feature: FeatureSel::SketchChain(chain.id),
                },
            );
            entries.push(LoopEntry { entity: name.clone(), chain_id: chain.id, label });
            loops.push(curves);
        }
    }

    let tol = max_tol.clamp(MIN_JOIN_TOLERANCE, MAX_JOIN_TOLERANCE);
    let verdicts = nest_loops(&loops, tol).map_err(|e| {
        GenError::Invalid(format!(
            "cannot determine inside vs outside automatically across DXF drawings ({e}). {}",
            dxf_way_out::CROSSING
        ))
    })?;

    let mut roles = HashMap::with_capacity(entries.len());
    for (i, entry) in entries.iter().enumerate() {
        let mapped = match verdicts.get(i) {
            Some(Ok(n)) => {
                let same_drawing_parent = n
                    .parent
                    .and_then(|p| entries.get(p))
                    .filter(|p| p.entity == entry.entity)
                    .map(|p| p.chain_id);
                Ok(CombinedRole { role: n.role, same_drawing_parent })
            }
            Some(Err(CombinedNestError::SelfCrossing { at })) => Err((
                format!("the closed loop crosses or touches itself at ({}, {}).", at.x, at.y),
                dxf_way_out::CROSSING,
            )),
            Some(Err(CombinedNestError::ZeroArea)) => Err((
                "the closed loop encloses no area.".to_owned(),
                dxf_way_out::CROSSING,
            )),
            Some(Err(CombinedNestError::Ambiguous { other, at })) => {
                let other_label = entries.get(*other).map_or("another contour", |e| e.label.as_str());
                Err((
                    format!(
                        "nesting across drawings is ambiguous: {other_label} crosses, touches, or overlaps a loop at ({}, {}).",
                        at.x, at.y
                    ),
                    dxf_way_out::CROSSING,
                ))
            }
            None => Err((
                "the closed loop had no nesting result.".to_owned(),
                dxf_way_out::CONTOUR,
            )),
        };
        roles.insert((entry.entity.clone(), entry.chain_id), mapped);
    }
    Ok(Some(CombinedNestMap { roles, unsure_outline, hatched_profiles }))
}

/// Lenient wrapper for UI metadata (`sketch_chain_infos_fresh`).
pub(super) fn for_src_lenient(world: &World, src: &SrcRef) -> Option<CombinedNestMap> {
    for_src(world, src).ok().flatten()
}
