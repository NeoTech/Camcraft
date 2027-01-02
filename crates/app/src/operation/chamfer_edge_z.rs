//! The picked edge's own Z under each open 2D Chamfer run (#5621): the
//! kernel reads a run's wall just under it when Top of Part Z stands above
//! the edge.
//!
//! Provenance: this codebase's selection walk
//! (`selection::selection_geometry_in`); no vendor material consulted.

use super::*;

/// XY distance (mm) within which a picked chain's end is a point of a run.
const ON_RUN: f64 = 1e-4;
/// A chain whose Z spans more than this (mm) has no single level.
const LEVEL: f64 = 1e-6;

/// For each run of `runs`, the Z of the picked open model chains that
/// spell it, in the frame of the selection walk: `Some(z)` when each such
/// chain is level at the one `z`, else `None`. `None` keeps the kernel's
/// read under Top of Part Z alone. A pick that does not resolve gives
/// nothing here: the selection walk refuses it by name.
pub(super) fn of_runs(world: &World, setup: Option<&str>, items: &[GeoSel], runs: &[Vec<Point2>]) -> Vec<Option<f64>> {
    let opframe = OpFrame::new(setup.map(str::to_owned), None);
    let mut edges: Vec<(Point2, Point2, Option<f64>)> = Vec::new();
    for g in items {
        let FeatureSel::Chain(cid) = g.feature else {
            continue;
        };
        let Some(entity) = model::find_by_name(world, &g.entity) else {
            continue;
        };
        let Some(features) = model::features_of(world, &entity) else {
            continue;
        };
        let Some(c) = crate::pick::resolve_chain_of(world, &entity, &features, cid) else {
            continue;
        };
        if c.closed {
            continue;
        }
        let loc = opframe.pose_in_setup(world, &entity).unwrap_or_default();
        let pts: Vec<Point3> = feature::chain_points(&features, &c)
            .iter()
            .map(|p| transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot))
            .collect();
        let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
            continue;
        };
        let (lo, hi) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| (lo.min(q.z), hi.max(q.z)));
        let z = (lo.is_finite() && hi.is_finite() && hi - lo <= LEVEL).then_some(hi);
        edges.push((Point2::new(first.x, first.y), Point2::new(last.x, last.y), z));
    }
    runs.iter().map(|run| level_of(run, &edges)).collect()
}

/// The one level of the chains whose two ends lie on `run`.
fn level_of(run: &[Point2], edges: &[(Point2, Point2, Option<f64>)]) -> Option<f64> {
    let on = |q: Point2| run.iter().any(|v| (v.x - q.x).hypot(v.y - q.y) <= ON_RUN);
    let mut level: Option<f64> = None;
    for (a, b, z) in edges {
        if !(on(*a) && on(*b)) {
            continue;
        }
        let z = (*z)?;
        match level {
            None => level = Some(z),
            Some(l) if (l - z).abs() > LEVEL => return None,
            Some(_) => {}
        }
    }
    level
}

/// #10080: for each closed loop of `loops`, the Z of the picked model chains
/// (open or closed) whose points all lie on that loop in the selection frame.
/// `Some(z)` when at least one picked chain lies on the loop and all such
/// chains are level at the same `z`; else `None`.
pub(super) fn of_loops(world: &World, setup: Option<&str>, items: &[GeoSel], loops: &[crate::geo2d::Loop]) -> Vec<Option<f64>> {
    let opframe = OpFrame::new(setup.map(str::to_owned), None);
    let mut chains: Vec<(Vec<Point2>, Option<f64>)> = Vec::new();
    for g in items {
        let FeatureSel::Chain(cid) = g.feature else {
            continue;
        };
        let Some(entity) = model::find_by_name(world, &g.entity) else {
            continue;
        };
        let Some(features) = model::features_of(world, &entity) else {
            continue;
        };
        let Some(c) = crate::pick::resolve_chain_of(world, &entity, &features, cid) else {
            continue;
        };
        let loc = opframe.pose_in_setup(world, &entity).unwrap_or_default();
        let pts: Vec<Point3> = feature::chain_points(&features, &c)
            .iter()
            .map(|p| transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot))
            .collect();
        if pts.is_empty() {
            continue;
        }
        let (lo, hi) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| (lo.min(q.z), hi.max(q.z)));
        let z = (lo.is_finite() && hi.is_finite() && hi - lo <= LEVEL).then_some(hi);
        chains.push((pts.iter().map(|q| Point2::new(q.x, q.y)).collect(), z));
    }
    loops
        .iter()
        .map(|lp| {
            let verts = lp.points();
            let on_seg = |q: Point2, a: Point2, b: Point2| {
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let len2 = dx * dx + dy * dy;
                if len2 <= 1e-18 {
                    return (q.x - a.x).hypot(q.y - a.y) <= ON_RUN;
                }
                let t = (((q.x - a.x) * dx + (q.y - a.y) * dy) / len2).clamp(0.0, 1.0);
                (q.x - (a.x + t * dx)).hypot(q.y - (a.y + t * dy)) <= ON_RUN
            };
            let on_loop = |q: Point2| {
                (0..verts.len()).any(|i| on_seg(q, verts[i], verts[(i + 1) % verts.len()]))
            };
            let mut level: Option<f64> = None;
            for (pts, z) in &chains {
                if !pts.iter().all(|q| on_loop(*q)) {
                    continue;
                }
                let z = (*z)?;
                match level {
                    None => level = Some(z),
                    Some(l) if (l - z).abs() > LEVEL => return None,
                    Some(_) => {}
                }
            }
            level
        })
        .collect()
}

/// #10080: Top of Part Z against the picked edges under it. A closed edge
/// at or below the virtual cone tip is refused: no part of the cone can
/// reach it. An edge the cone still spans is kept with a note, for Top of
/// Part Z is lifted on purpose for a flat tip (#5621); so is an open run.
/// `pick_top` (None on a tilted operation) stands in where a closed loop
/// has no chain level of its own, as on a picked face.
pub(super) fn over_edge(
    cp: &crate::machining2d::ChamferParams,
    closed: bool,
    loop_z: &[Option<f64>],
    run_z: &[Option<f64>],
    pick_top: Option<f64>,
) -> Result<Option<String>, GenError> {
    const SLACK: f64 = 1e-4;
    let Some(pick_top) = pick_top else {
        return Ok(None);
    };
    let ring = closed.then(|| loop_z.iter().copied().flatten().reduce(f64::max).unwrap_or(pick_top));
    if let Some(z) = ring
        && z <= cp.tip_z() + SLACK
    {
        return Err(GenError::Invalid(format!(
            "2D Chamfer: the picked edge is at Z{z:.3} and the whole cone stays above it (tip at Z{:.3}), \
             so nothing would be cut - set Top of Part Z ({:.3}) to selection top",
            cp.tip_z(),
            cp.top_z
        )));
    }
    let low = ring.into_iter().chain(run_z.iter().copied().flatten()).reduce(f64::min);
    Ok(low.filter(|z| *z < cp.top_z - SLACK).map(|z| {
        format!(
            "Top of Part Z ({:.3}) is {:.3} mm above the picked edge (Z{z:.3}): the chamfer comes out smaller than its \
             width, or is not cut at all; set Top of Part Z to selection top unless it is lifted for a flat tip",
            cp.top_z,
            cp.top_z - z
        )
    }))
}
