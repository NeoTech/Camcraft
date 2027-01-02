//! One-sided arc fit for a wall walk (#1579): when the walk knows on
//! which side of travel its part lies, the fitted circle may pass a
//! vertex only on the air side, never between the vertex and the wall.
//!
//! The two-sided fit (`arcs::arc_over`) lets a vertex stand up to half
//! the fit tolerance off its circle in either direction. Toward the part
//! that is a cut past a verified point, and the verifier forgives only
//! its fixed gouge allowance (0.01 mm), not the operation's tolerance -
//! so a coarse fit (0.1) on a tessellated round wall posted arcs that
//! the verify then held as gouges. Here the circle stays through the
//! run's two end vertices (the arc's endpoints are path points, so the
//! chaining stays exact) and its centre moves along their chord's
//! perpendicular bisector until no interior vertex lies on the part
//! side. Each vertex bounds the centre's offset `t` along that bisector
//! linearly, so the feasible offsets are one interval; the offset
//! nearest the two-sided circle is taken. No interval: no arc.
//!
//! Provenance: circle-through-two-points family and the power of a
//! point (elementary plane geometry); no vendor material consulted.

use crate::geo2d::{Point2, Region};

use super::arc_proof::{self, ProofTally};
use super::arcs::{ARC_FIT_TOL, Seg, fit_arcs, fit_arcs_sided};
use super::fillet::{Legal, fillet_corners_except};
use super::fillet_tally::{FilletTally, Fitted, fitted_joints, next_visit};

// #9241: the proof of a sided arc against the wall.
#[path = "arc_wall_bow.rs"]
mod arc_wall_bow;
#[path = "ring_arc_main.rs"]
pub(super) mod ring_arc_main;
#[path = "ring_arc_twin.rs"]
pub mod ring_arc_twin;
pub use arc_wall_bow::RING_BOW_LEAVE;
use arc_wall_bow::{Walk, proved};

/// The side of a ring walk `w` on which the cutter-centre area `center`
/// lies (#5440, shared with the 2D rings by #7126): `Some(true)` when the
/// area is left of travel at the walk's first chord, `None` when both or
/// neither side of it are in the area (an inner ring, a degenerate walk).
pub(crate) fn area_left(center: &Region, w: &[Point2]) -> Option<bool> {
    let (a, b) = (*w.first()?, *w.get(1)?);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx.hypot(dy);
    if l.is_nan() || l <= 1e-9 {
        return None;
    }
    let (h, m) = (0.05, Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5));
    let left = center.contains(Point2::new(m.x - dy / l * h, m.y + dx / l * h));
    let right = center.contains(Point2::new(m.x + dy / l * h, m.y - dx / l * h));
    (left != right).then_some(left)
}

/// A ring's arc fit (#7126): an arc on the edge of the cutter-centre area
/// is fitted again on the area's side only, so no arc passes a ring vertex
/// toward the wall. The two-sided fit spent up to half of `tol` there, and
/// a meshed wall whose chord excess takes more than the other half of the
/// verifier's allowance was then held as a gouge at stock to leave 0.
/// The side is read on each arc's own run of vertices, not once for the
/// pass: one pass can run along a wall with the area on its left, link
/// across, and run along another wall with the area on its right. A run
/// with the area on both sides (an inner ring) keeps its two-sided arc.
/// Every arc ends on a pass vertex, so the runs chain exactly.
/// #9241: `(diameter, leave)` are the tool's diameter and the radial stock
/// to leave. Under a leave of less than `RING_BOW_LEAVE`, a
/// sided arc that bows past the verifier's reading of the wall goes back
/// to the lines of its vertices (`arc_wall_bow`) and is counted in
/// `tally` as refused. Each chord is read with its own side of the area,
/// which need not be the one that the fit read on the first.
pub(crate) fn ring_fit(pass: &[Point2], tol: f64, center: &Region, dl: (f64, f64), tally: &mut ProofTally) -> Vec<Seg> {
    ring_fit_held(pass, tol, center, dl, tally, &mut |_, _| {})
}

/// [`ring_fit`], with each vertex of an arc that went back to lines
/// handed to `held` as the fit had it: no corner (a vertex between two
/// lines of one such arc, and an end of it where the arc ran on straight
/// into its neighbour), or the joint of the two fitted pieces. A caller
/// that rounds the walk's corners judges those vertices as fitted
/// (`fillet_corners_except`), so that the rounding leaves no stock there
/// that it would not leave with the arc.
pub(crate) fn ring_fit_held(
    pass: &[Point2],
    tol: f64,
    center: &Region,
    (diameter, leave): (f64, f64),
    tally: &mut ProofTally,
    held: &mut dyn FnMut(usize, Fitted),
) -> Vec<Seg> {
    // A closed pass runs on past its seam.
    let closed = pass.len() > 2 && pass.first() == pass.last();
    let read = (leave.is_nan() || leave < RING_BOW_LEAVE) && !ring_arc_main::main_fit();
    let mut out = Vec::new();
    // The walk before any arc went back to lines, and the ends of those.
    let (mut fit, mut ends) = (Vec::new(), Vec::new());
    let mut at = 0usize;
    for seg in fit_arcs(pass, tol) {
        match &seg {
            Seg::Line(qs) => at += qs.len(),
            Seg::Arc { to, .. } => {
                let end = pass.iter().skip(at + 1).position(|q| q == to).map(|k| at + 1 + k);
                if let Some(run) = end.and_then(|e| pass.get(at..=e)) {
                    let (from, e) = (at, at + run.len() - 1);
                    at = e;
                    if let Some(side) = run.windows(2).find_map(|w| area_left(center, w)) {
                        let sided = fit_arcs_sided(run, tol, Some(side));
                        if read {
                            fit.extend(sided.iter().cloned());
                            let sides: Vec<Option<bool>> = run.windows(2).map(|w| area_left(center, w)).collect();
                            // The pass's point before the run and the one after it: a closed pass runs on.
                            let before = if from > 0 { pass.get(from - 1) } else { pass.get(pass.len().wrapping_sub(2)).filter(|_| closed) };
                            let after = pass.get(e + 1).or_else(|| pass.get(1).filter(|_| closed));
                            let walk = Walk { run, side, sides: &sides, rho: 0.5 * diameter + leave, ends: (before.copied(), after.copied()) };
                            let arcs = |s: &[Seg]| s.iter().filter(|s| matches!(s, Seg::Arc { .. })).count();
                            let (fitted, was) = (arcs(&sided), tally.refused);
                            let read = proved(&walk, sided, &mut tally.refused, &mut |k, end| if end { ends.push(from + k) } else { held(from + k, Fitted::NoCorner) });
                            // An arc that went back to lines can leave pieces that stay arcs.
                            tally.pieces += (arcs(&read) + tally.refused - was).saturating_sub(fitted);
                            out.extend(read);
                        } else {
                            out.extend(sided);
                        }
                        continue;
                    }
                }
            }
        }
        if read {
            fit.push(seg.clone());
        }
        out.push(seg);
    }
    if !ends.is_empty() {
        let joints = fitted_joints(&fit, pass);
        // The seam of a closed pass is one vertex at its two indexes.
        let twin = |v: usize| (closed && (v == 0 || v + 1 == pass.len())).then(|| pass.len() - 1 - v);
        ends.iter().filter_map(|v| joints.iter().find(|(q, _)| q == v)).for_each(|(v, f)| [Some(*v), twin(*v)].into_iter().flatten().for_each(|k| held(k, *f)));
    }
    out
}

/// #9241: [`ring_fit`] of `pass` in `legal.region`, then its corners
/// rounded at `rho` (`blend_turns` where the walk is posted as rounded:
/// the keep-out pocket). The fitted arcs are counted in `tally` as on
/// the walk that is not rounded, so the arc note names a held arc here
/// too; the vertices of a held arc are judged as the fit had them.
pub(crate) fn ring_fit_rounded(pass: &[Point2], tol: f64, dl: (f64, f64), (rho, legal): (f64, &Legal), tally: &mut ProofTally) -> (Vec<Seg>, FilletTally) {
    let Some(first) = pass.first() else {
        return (Vec::new(), FilletTally::default());
    };
    let mut held = std::collections::HashMap::new();
    let segs = ring_fit_held(pass, tol, legal.region, dl, tally, &mut |k, f| _ = held.insert(k, f));
    tally.arcs += segs.iter().filter(|s| matches!(s, Seg::Arc { .. })).count();
    let mut at = 0;
    let mut fitted = |v: Point2| {
        at = next_visit(pass, at, v);
        held.get(&at).filter(|_| pass.get(at) == Some(&v)).copied()
    };
    let (walk, t, _) = fillet_corners_except(&segs, *first, rho, ARC_FIT_TOL, legal, &|_| false, &mut fitted);
    (walk, t)
}

/// How far a vertex may stand on the part side of a fitted arc before
/// the fit counts it (#1579), in mm. Far above the rounding noise of a
/// true circle (1e-9 refused exact holes and bores whose vertices sat
/// 1e-12 off), ten times below the verifier's `GOUGE_TOL` (0.01) - so no
/// arc passes a vertex near what the verify would hold as a gouge.
pub(super) const ARC_SIDE_SLACK: f64 = 1e-3;

/// How many refused run ends a sided fit looks past before its run ends
/// (#1579): see `arcs::fit_arcs_sided`.
pub(super) const ARC_SIDE_LOOKAHEAD: usize = 4;

/// The circle a run takes on a wall walk whose air is left of travel
/// when `air_left` is `Some(true)` (`None`: the two-sided `(c, r)` as it
/// is). The centre is left of travel on a `ccw` arc, so the part is on
/// the centre's side exactly when the air is not. A vertex within
/// [`ARC_SIDE_SLACK`] of the two-sided circle (rounding noise on a true
/// circle) keeps that circle, so an exact bore or boss fits as before;
/// only a vertex past the slack moves the centre ([`one_sided`], an open
/// run) or refuses the arc (a `closing` ring, whose circle has no chord
/// to slide along). `None`: no arc.
pub(super) fn sided(run: &[Point2], c: Point2, r: f64, ccw: bool, closing: bool, air_left: Option<bool>) -> Option<(Point2, f64)> {
    let Some(air_left) = air_left else {
        return Some((c, r));
    };
    let part_in = air_left != ccw;
    if air_side_holds(run, c, r, part_in, ARC_SIDE_SLACK) {
        Some((c, r))
    } else if closing {
        None
    } else {
        let (a, b) = (*run.first()?, *run.last()?);
        one_sided(run, a, b, c, part_in)
    }
}

/// The circle through `a` and `b` nearest `(c, _)` that keeps every
/// point of `run` on the air side: inside or on the circle when the part
/// lies on the centre's side of the arc (`part_in`, an outside wall), on
/// or outside it otherwise (a pocket wall). `None` when no such circle
/// exists or the chord `a`-`b` is degenerate.
pub(super) fn one_sided(run: &[Point2], a: Point2, b: Point2, c: Point2, part_in: bool) -> Option<(Point2, f64)> {
    let m = Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    if !(len.is_finite() && len > 0.0) {
        return None;
    }
    let n = Point2::new(-dy / len, dx / len);
    let h2 = (len * 0.5).powi(2);
    // Centre c(t) = m + t n, radius^2 = h^2 + t^2. A point p is inside
    // or on the circle iff |p-m|^2 - h^2 <= 2 t (p-m).n - linear in t.
    // The end vertices are on every circle of the family: only the
    // interior ones bound `t` (their rounding noise would not).
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for p in run.iter().take(run.len().saturating_sub(1)).skip(1) {
        let (px, py) = (p.x - m.x, p.y - m.y);
        let q = px * px + py * py - h2;
        let k = px * n.x + py * n.y;
        if !(q.is_finite() && k.is_finite()) {
            return None;
        }
        // inside: 2tk >= q; outside: 2tk <= q.
        let (k, q) = if part_in { (k, q) } else { (-k, -q) };
        if k.abs() <= f64::EPSILON {
            // The bound does not depend on t: a point on the chord's own
            // line, which is on the air side only when q <= 0.
            if q > 0.0 {
                return None;
            }
        } else if k > 0.0 {
            lo = lo.max(q / (2.0 * k));
        } else {
            hi = hi.min(q / (2.0 * k));
        }
    }
    if lo > hi {
        return None;
    }
    let t0 = (c.x - m.x) * n.x + (c.y - m.y) * n.y;
    let t = t0.clamp(lo, hi);
    if !t.is_finite() {
        return None;
    }
    let center = Point2::new(m.x + t * n.x, m.y + t * n.y);
    let r = (h2 + t * t).sqrt();
    r.is_finite().then_some((center, r))
}

/// True when every point of `run` lies on the air side of the circle
/// `(c, r)` within `slack` (see [`one_sided`] for `part_in`): the check
/// a closing ring takes, whose circle has no chord to slide along.
pub(super) fn air_side_holds(run: &[Point2], c: Point2, r: f64, part_in: bool, slack: f64) -> bool {
    run.iter().all(|p| {
        let s = (p.x - c.x).hypot(p.y - c.y) - r;
        if part_in { s <= slack } else { s >= -slack }
    })
}

/// True when every vertex a sweep split into `k` pieces ends a piece on
/// (the run's `len * m / k`, `0 < m < k`, as `arcs::fit_arcs_sided`
/// splits) lies within [`ARC_SIDE_SLACK`] of the circle `(c, r)`.
pub(super) fn splits_on_circle(run: &[Point2], c: Point2, r: f64, k: usize) -> bool {
    let last = run.len().saturating_sub(1);
    (1..k).all(|m| {
        run.get(last * m / k)
            .is_some_and(|p| ((p.x - c.x).hypot(p.y - c.y) - r).abs() <= ARC_SIDE_SLACK)
    })
}
