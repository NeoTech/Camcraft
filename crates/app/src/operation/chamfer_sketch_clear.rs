//! #10357: unpicked contours (closed or open) of the same DXF drawing must
//! stay clear of a 2D Chamfer cone's top radius around each picked chain.
//!
//! Provenance: public chamfer-mill cone geometry (`top_r = minimum_cone_radius
//! + width`, so the cone rim reaches `2 * minimum_cone_radius + width` from the
//! picked wall). No vendor material consulted.

use std::collections::BTreeSet;
use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::sketch_chains::ChainId;
use crate::machining2d::{ChamferParams, GenError, Side};

use super::super::contour_sketch::ResolvedSketchChain;
use super::super::contour_sketch_clear::Unpicked;
use super::super::contour_sketch_pick::transform_chain_pts;
use super::super::{FeatureSel, GeoSel, OpParams, SrcRef};

/// Collect all unpicked chains (closed and open) from the drawings referenced
/// by `items`.
pub(super) fn unpicked(
    world: &World,
    items: &[ResolvedSketchChain],
    tolerance: f64,
) -> Result<Vec<Unpicked>, GenError> {
    let mut out = Vec::new();
    let drawings: BTreeSet<&str> = items.iter().filter(|i| i.closed).map(|i| i.entity.as_str()).collect();
    for name in drawings {
        let Some((entity, sketch)) = crate::sketch::find(world, name) else { continue };
        let Some(pose) = crate::sketch::world_pose(world, &entity) else { continue };
        let picked: BTreeSet<ChainId> = items.iter().filter(|i| i.entity == name).map(|i| i.chain_id).collect();
        for chain in sketch.data.chains().all().filter(|c| !picked.contains(&c.id())) {
            let closed = chain.is_closed();
            let pts = transform_chain_pts(pose, &chain.sample(tolerance))?;
            if pts.len() < if closed { 3 } else { 2 } {
                continue;
            }
            let feature = FeatureSel::SketchChain(chain.id());
            let label = crate::pick::geo_label(world, &GeoSel { entity: name.to_owned(), feature });
            out.push(Unpicked {
                entity: name.to_owned(),
                label,
                pts,
                error: chain.chord_error(tolerance),
                closed,
            });
        }
    }
    Ok(out)
}

/// Refuse when the cone sweeping along any picked chain cuts over an unpicked
/// contour (closed or open) of the same drawing.
pub(super) fn check(
    chains: &[(String, String, Region, bool, f64)],
    others: &[Unpicked],
    cp: &ChamferParams,
) -> Result<(), GenError> {
    if others.is_empty() {
        return Ok(());
    }
    let r0 = cp.minimum_cone_radius;
    let top_r = r0 + cp.width;
    if !(top_r.is_finite() && top_r > 0.0) {
        return Ok(());
    }
    let reach = 2.0 * r0 + cp.width;
    for (entity, label, region, inside, sample_err) in chains {
        let has_same = others.iter().any(|u| &u.entity == entity);
        if !has_same {
            continue;
        }
        let center = if r0 > 0.0 {
            region.offset(if *inside { -r0 } else { r0 })?
        } else {
            region.clone()
        };
        let loops = center.loops();
        if loops.is_empty() {
            continue;
        }
        for u in others.iter().filter(|u| &u.entity == entity) {
            let limit = top_r + *sample_err + u.error;
            if let Some(d) = loops_to_polyline_dist(loops, &u.pts, u.closed, limit) {
                let wall_gap = (d + r0).max(0.0);
                return Err(GenError::Invalid(format!(
                    "{label}: chamfer cone cuts over unpicked contour {} (needs {reach:.3} mm clearance \
                     from the picked edge for tip offset {r0} mm and width {} mm; nearest unpicked wall \
                     is {wall_gap:.3} mm away, cone centre {d:.3} mm from the wall)",
                    u.label, cp.width
                )));
            }
        }
    }
    Ok(())
}

/// Stamp salt for #10357: marks a pre-fix saved path `Stale` only when an
/// unpicked contour lies within the chamfer cone's top radius.
pub(super) fn stamp(world: &World, src: &SrcRef, params: &OpParams, hash: &mut std::hash::DefaultHasher) {
    let OpParams::Chamfer2D { width, minimum_cone_radius, .. } = params else { return };
    if !super::is_sketch_chamfer(world, src, params) {
        return;
    }
    let Ok(plan) = super::resolve_plan(world, src, params) else { return };
    if plan.others.is_empty() {
        return;
    }
    let r0 = *minimum_cone_radius;
    let top_r = r0 + *width;
    if !(top_r.is_finite() && top_r > 0.0) {
        return;
    }
    for item in &plan.items {
        let Ok(ring) = Loop::new(item.pts.clone()) else { continue };
        let Ok(region) = Region::new(vec![ring]) else { continue };
        let inside = item.eff_side == Some(Side::Inside);
        let center = if r0 > 0.0 {
            let Ok(c) = region.offset(if inside { -r0 } else { r0 }) else { continue };
            c
        } else {
            region
        };
        let loops = center.loops();
        if plan.others.iter().filter(|u| u.entity == item.entity).any(|u| {
            loops_to_polyline_dist(loops, &u.pts, u.closed, top_r + item.sample_error + u.error).is_some()
        }) {
            hash.write(b"chamfer-sketch-neighbour-clear-10357");
            return;
        }
    }
}

/// Returns `Some(d)` if any segment pair between `loops` and polyline `pts` is
/// strictly closer than `limit`.
fn loops_to_polyline_dist(loops: &[Loop], pts: &[Point2], closed: bool, limit: f64) -> Option<f64> {
    let seg_count = if closed { pts.len() } else { pts.len().saturating_sub(1) };
    let mut best: Option<f64> = None;
    for lp in loops {
        let rp = lp.points();
        if rp.len() < 2 {
            continue;
        }
        for i in 0..rp.len() {
            let a1 = rp[i];
            let a2 = rp[(i + 1) % rp.len()];
            for j in 0..seg_count {
                let b1 = pts[j];
                let b2 = pts[(j + 1) % pts.len()];
                let d = seg_dist(a1, a2, b1, b2);
                if d < limit && best.is_none_or(|b| d < b) {
                    best = Some(d);
                    if d == 0.0 {
                        return Some(0.0);
                    }
                }
            }
        }
    }
    best
}

fn seg_dist(a1: Point2, a2: Point2, b1: Point2, b2: Point2) -> f64 {
    if segs_intersect(a1, a2, b1, b2) {
        return 0.0;
    }
    pt_seg_dist(a1, b1, b2)
        .min(pt_seg_dist(a2, b1, b2))
        .min(pt_seg_dist(b1, a1, a2))
        .min(pt_seg_dist(b2, a1, a2))
}

fn pt_seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

fn cross(o: Point2, a: Point2, b: Point2) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn on_seg(o: Point2, a: Point2, p: Point2) -> bool {
    p.x >= o.x.min(a.x) - 1e-12
        && p.x <= o.x.max(a.x) + 1e-12
        && p.y >= o.y.min(a.y) - 1e-12
        && p.y <= o.y.max(a.y) + 1e-12
}

fn segs_intersect(a1: Point2, a2: Point2, b1: Point2, b2: Point2) -> bool {
    let d1 = cross(b1, b2, a1);
    let d2 = cross(b1, b2, a2);
    let d3 = cross(a1, a2, b1);
    let d4 = cross(a1, a2, b2);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    (d1 == 0.0 && on_seg(b1, b2, a1))
        || (d2 == 0.0 && on_seg(b1, b2, a2))
        || (d3 == 0.0 && on_seg(a1, a2, b1))
        || (d4 == 0.0 && on_seg(a1, a2, b2))
}
