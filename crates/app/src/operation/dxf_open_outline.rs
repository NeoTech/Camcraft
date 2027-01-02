//! Open-outline classification and unpicked DXF contour collection (#10293).
//!
//! Divides open DXF chains into parts of a broken/open outline (kept clear by
//! half of the kerf) versus standalone lines such as centre marks, bend lines
//! and dimension lines (which keep their rule of today). `#10249` shares this
//! classification rule (see `docs/decisions/10293-plasma-unpicked-dxf-contours.md`).
//!
//! Provenance: clean-room 2D polyline straightness and endpoint-adjacency test
//! over `geo2d` and `geometry::sketch_chains`; no vendor material consulted.

use std::collections::BTreeSet;

use flecs_ecs::prelude::World;

use crate::geo2d::{segments_cross, Point2};
use crate::geometry::sketch_chains::{ChainId, OpenChain, SketchChainRef, SketchChains};
use crate::machining2d::GenError;
use crate::plasma::KeepClearContour;

use super::contour_sketch::ResolvedSketchChain;
use super::contour_sketch_pick::transform_chain_pts;
use super::{FeatureSel, GeoSel};

/// Perpendicular / overhang deviation beyond which an open chain is non-straight (mm).
const STRAIGHT_TOL: f64 = 0.01;
/// Maximum corner gap between two non-collinear open segments of one broken outline (mm).
const CORNER_GAP_LIMIT: f64 = 1.0;

fn dist2d(a: Point2, b: Point2) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

fn perp_to_line(p: Point2, a: Point2, b: Point2, chord: f64) -> f64 {
    ((p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)).abs() / chord
}

fn is_single_straight(pts: &[Point2]) -> bool {
    if pts.len() < 2 {
        return true;
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let chord = dx.hypot(dy);
    if chord <= 1e-6 {
        return pts.iter().all(|&p| dist2d(a, p) <= STRAIGHT_TOL);
    }
    pts.iter().all(|&p| {
        let perp = perp_to_line(p, a, b, chord);
        let proj = ((p.x - a.x) * dx + (p.y - a.y) * dy) / chord;
        perp <= STRAIGHT_TOL && proj >= -STRAIGHT_TOL && proj <= chord + STRAIGHT_TOL
    })
}

fn polyline_crosses_segment(poly: &[Point2], a: Point2, b: Point2) -> bool {
    poly.windows(2).any(|w| segments_cross(w[0], w[1], a, b))
}

fn endpoints_near(a0: Point2, a1: Point2, b0: Point2, b1: Point2) -> bool {
    dist2d(a0, b0) <= CORNER_GAP_LIMIT
        || dist2d(a0, b1) <= CORNER_GAP_LIMIT
        || dist2d(a1, b0) <= CORNER_GAP_LIMIT
        || dist2d(a1, b1) <= CORNER_GAP_LIMIT
}

/// True when `chain` is part of an open or broken outline (vs a centre mark or bend line).
///
/// A chain is an outline when it bends, curves, or doubles back off its chord
/// by more than `0.01 mm`, or when it is a single straight segment on the same layer
/// as a non-collinear, non-crossing open chain whose endpoint lies within `1.0 mm`
/// of one of its ends.
pub(super) fn is_open_outline(chain: &OpenChain, pts: &[Point2], others: &[(&OpenChain, Vec<Point2>)]) -> bool {
    if pts.len() < 2 {
        return false;
    }
    if !is_single_straight(pts) {
        return true;
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let chord = dist2d(a, b);
    if chord <= 1e-6 {
        return false;
    }
    others.iter().any(|(other, q_pts)| {
        other.id != chain.id
            && other.layer == chain.layer
            && q_pts.len() >= 2
            && q_pts.iter().any(|&q| perp_to_line(q, a, b, chord) > STRAIGHT_TOL)
            && !polyline_crosses_segment(q_pts, a, b)
            && endpoints_near(a, b, q_pts[0], q_pts[q_pts.len() - 1])
    })
}

/// Sample all open chains of `chains` once for repeated classification queries.
pub(super) fn sampled_open_chains(chains: &SketchChains, chord_tol: f64) -> Vec<(&OpenChain, Vec<Point2>)> {
    chains
        .all()
        .filter_map(|c| match c {
            SketchChainRef::Open(open) => Some((open, c.sample(chord_tol))),
            SketchChainRef::Closed(_) => None,
        })
        .collect()
}

/// True if `sketch` contains any unpicked closed contour or unpicked open outline.
pub(super) fn has_unpicked_obstacle(chains: &SketchChains, picked: &BTreeSet<ChainId>, chord_tol: f64) -> bool {
    if chains.closed.iter().any(|c| !picked.contains(&c.id)) {
        return true;
    }
    let open = sampled_open_chains(chains, chord_tol);
    open.iter().any(|(c, pts)| !picked.contains(&c.id) && is_open_outline(c, pts, &open))
}

/// Collect all unpicked closed contours and open outlines from every DXF profile in `items`.
pub(super) fn unpicked_keep_clear(
    world: &World,
    items: &[ResolvedSketchChain],
    chord_tol: f64,
) -> Result<Vec<KeepClearContour>, GenError> {
    let mut out = Vec::new();
    let drawings: BTreeSet<&str> = items.iter().map(|i| i.entity.as_str()).collect();
    for name in drawings {
        let Some((entity, sketch)) = crate::sketch::find(world, name) else { continue };
        let Some(pose) = crate::sketch::world_pose(world, &entity) else { continue };
        let picked: BTreeSet<ChainId> = items.iter().filter(|i| i.entity == name).map(|i| i.chain_id).collect();
        let chains = sketch.data.chains();
        let open = sampled_open_chains(chains, chord_tol);
        for c in chains.all() {
            if picked.contains(&c.id()) {
                continue;
            }
            let pts = match c {
                SketchChainRef::Closed(_) => c.sample(chord_tol),
                SketchChainRef::Open(oc) => {
                    let Some((_, s)) = open.iter().find(|(o, _)| o.id == oc.id) else { continue };
                    if !is_open_outline(oc, s, &open) {
                        continue;
                    }
                    s.clone()
                }
            };
            let world_pts = transform_chain_pts(pose, &pts)?;
            if world_pts.len() < 2 {
                continue;
            }
            let feature = FeatureSel::SketchChain(c.id());
            let label = crate::pick::geo_label(world, &GeoSel { entity: name.to_owned(), feature });
            out.push(KeepClearContour { label, pts: world_pts, closed: c.is_closed() });
        }
    }
    Ok(out)
}
