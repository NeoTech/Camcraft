//! #10093: the lead-in at the mouth of a tapped hole. It is the one wall over
//! the mouth that the tap drill may cut.
//!
//! Provenance: our own reading of a drawn hole's outline, on the rule of #10070
//! (a draft that starts at the wall is part of its piece of metal). No vendor
//! material consulted.
//!
//! A facet is part of the lead-in only when it is in a band that
//! - **starts at the mouth**: its low edge is the top of the wall at D1, or the
//!   top of the band under it;
//! - **goes round the axis**: the facets with that low edge and one high edge,
//!   each at one height and one radius, close the full circle;
//! - **only opens**: it gets wider upward, and at least as much as the band
//!   under it. A bore of another size over a short cone does not;
//! - **is low**: what it has over one pitch above the mouth is outside the
//!   drill. That is the limit of the credit itself.
//!
//! A shoulder on one side fails the second test, whatever its draft is.
//!
//! The lead-in is free only where it is all that the drill cuts beside the wall
//! at D1 ([`only_lead_in`]). A hole with a second face inside the drill, also
//! one that no other test reads, stays refused. A leaning face is the floor of
//! the hole only at the foot of the wall at D1 of its own body ([`floor`]), and
//! a body with no wall at D1 has no floor: each of its faces is metal.

use super::tap_bore::{SAME_FEATURE, ThreadWall, edge_distance, nearest, steep_radii, top};
use crate::geometry::{Point3, Triangle};

/// A facet at the foot of the wall at D1 that leans more is the floor of the
/// hole or a chamfer, and no wall: the points of drills lean 0.7 and more.
const FLOOR_LEAN: f64 = 0.6;

/// A facet that leans more is level, if it is not higher than [`SAME_FEATURE`].
const LEVEL_LEAN: f64 = 0.99;

/// The rise of the point of a drill for each mm of radius: 0.601 at 118
/// degrees. With a sharper point a cone at the foot is no floor here.
const POINT_RISE: f64 = 0.62;

/// A gap between two facets of a band that is no gap, radians.
const SAME_ANGLE: f64 = 1e-3;

/// Whether the drill of radius `drill` cuts, above its `tip`, only the thread's
/// own `walls` about the axis `at` and the lead-in of each hole. `mouths` has
/// the top of the wall at D1 of each of `bodies`, or `None` for a body that
/// draws no such wall: each face of that body is metal that is no hole.
pub(super) fn only_lead_in(bodies: &[&[Triangle]], mouths: &[Option<f64>], at: [f64; 2], walls: &[ThreadWall], drill: f64, tip: f64) -> bool {
    bodies.iter().zip(mouths).all(|(facets, mouth)| {
        let mut cut = facets.iter().enumerate().filter(|(_, t)| reach_in(t, at, tip) < drill).peekable();
        if cut.peek().is_none() {
            return true;
        }
        let Some(mouth) = *mouth else { return false };
        let free = lead_in(facets, at, walls, mouth, drill);
        let wall: Vec<&Triangle> = facets.iter().filter(|t| own(t, at, walls)).collect();
        let foot = wall.iter().map(|t| low(t)).fold(f64::INFINITY, f64::min);
        // A piece at D1 on one side is no wall of a hole.
        goes_round(&wall, at) && cut.all(|(i, t)| own(t, at, walls) || level(t) || floor(t, at, walls, [foot, tip]) || free.get(i).copied().unwrap_or(false))
    })
}

/// Whether `t` is a facet of the wall at D1. The chord of a coarse one stands
/// inside the wall.
fn own(t: &Triangle, at: [f64; 2], walls: &[ThreadWall]) -> bool {
    let has = |r: f64| walls.iter().any(|w| w.has(r));
    steep_radii(t, at[0], at[1], 1.0).is_some_and(|r| r.into_iter().all(has)) && has(nearest(t, at[0], at[1]))
}

/// Whether `t` is level: what stands over or under it has sides, and each of
/// them is asked.
fn level(t: &Triangle) -> bool {
    t.a.is_finite() && t.b.is_finite() && t.c.is_finite() && top(t) - low(t) <= SAME_FEATURE && steep_radii(t, 0.0, 0.0, LEVEL_LEAN).is_none()
}

/// Whether `t` is the floor of the hole, or the chamfer at its open end. It
/// starts at the `foot` of the wall at D1 of its own body: its high edge is
/// there. From there it goes at least half of the way to the axis, or outward.
/// One that turns back sooner is a ridge, and the drill cuts it. It also cuts
/// one that goes in higher than its own point does, with its lowest at `tip`.
///
/// The lean alone never makes a floor.
fn floor(t: &Triangle, at: [f64; 2], walls: &[ThreadWall], [foot, tip]: [f64; 2]) -> bool {
    let Some(r) = steep_radii(t, at[0], at[1], 1.0) else { return false };
    let has = |r: f64| walls.iter().any(|w| w.has(r));
    let mut inward = f64::NEG_INFINITY;
    let starts = [t.a.z, t.b.z, t.c.z].into_iter().zip(r).all(|(z, r)| {
        let high = same(z, foot);
        if !high {
            inward = inward.max(r);
        }
        !high || has(r)
    });
    let least = walls.iter().map(|w| w.r - w.fit).fold(f64::INFINITY, f64::min);
    let goes = (inward <= 0.5 * least && foot <= tip + POINT_RISE * least) || nearest(t, at[0], at[1]) >= least;
    same(top(t), foot) && starts && goes && steep_radii(t, at[0], at[1], FLOOR_LEAN).is_none()
}

/// How near to the axis `at` the part of `t` over the `tip` of the drill comes:
/// 0 for a facet that the axis goes through, and for one that is not finite.
fn reach_in(t: &Triangle, at: [f64; 2], tip: f64) -> f64 {
    if !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
        return 0.0;
    }
    // One with no area is no surface: its neighbours are asked.
    if top(t) <= tip || steep_radii(t, at[0], at[1], 1.0).is_none() {
        return f64::INFINITY;
    }
    let side = |a: Point3, b: Point3| (b.x - a.x) * (at[1] - a.y) - (b.y - a.y) * (at[0] - a.x);
    let (u, v, w) = (side(t.a, t.b), side(t.b, t.c), side(t.c, t.a));
    if (u > 0.0 && v > 0.0 && w > 0.0) || (u < 0.0 && v < 0.0 && w < 0.0) {
        // The height of the facet where the axis goes through it.
        let z = (v * t.a.z + w * t.b.z + u * t.c.z) / (u + v + w);
        if z > tip {
            return 0.0;
        }
    }
    nearest_above(t, at, tip)
}

/// The lowest Z of `t`.
fn low(t: &Triangle) -> f64 {
    t.a.z.min(t.b.z).min(t.c.z)
}

/// A facet as a part of a band.
struct Strip<'a> {
    index: usize,
    facet: &'a Triangle,
    /// (z, r) of its low edge and of its high edge: the mean of the vertices.
    low: [f64; 2],
    high: [f64; 2],
}

/// Which of `facets` are the lead-in that starts at the height `mouth` of the
/// thread's own `walls` about the axis `at`, for a drill of radius `drill`.
fn lead_in(facets: &[Triangle], at: [f64; 2], walls: &[ThreadWall], mouth: f64, drill: f64) -> Vec<bool> {
    let mut free = vec![false; facets.len()];
    let strips: Vec<Strip<'_>> = facets.iter().enumerate().filter_map(|(index, t)| strip(index, t, at, mouth, drill)).collect();
    let limit = mouth + walls.iter().map(|w| w.pitch).fold(f64::INFINITY, f64::min);
    let is_low = |s: &Strip<'_>| s.high[0] <= limit + SAME_FEATURE || nearest_above(s.facet, at, limit) >= drill;
    // The top of the band before, (z, r), and how much that band opens.
    let (mut from, mut opens): ([f64; 2], f64) = ([mouth, f64::NAN], 0.0);
    loop {
        let starts = |s: &&Strip<'_>| {
            let r = s.low[1];
            same(s.low[0], from[0]) && if from[1].is_nan() { walls.iter().any(|w| w.has(r)) } else { same(r, from[1]) }
        };
        let next: Vec<&Strip<'_>> = strips.iter().filter(starts).collect();
        let band = next.iter().find_map(|seed| {
            let band: Vec<&Strip<'_>> = next.iter().copied().filter(|s| (0..2).all(|i| same(s.low[i], seed.low[i]) && same(s.high[i], seed.high[i]))).collect();
            let rise = seed.high[0] - seed.low[0];
            let wider = seed.high[1] - seed.low[1];
            (wider > 0.0 && wider >= opens * rise - SAME_FEATURE && band.iter().all(|s| is_low(s)) && goes_round(&band.iter().map(|s| s.facet).collect::<Vec<_>>(), at)).then_some((band, wider / rise))
        });
        let Some((band, slope)) = band else { return free };
        // Each band ends higher than it starts, so the loop ends.
        (from, opens) = (band[0].high, slope);
        band.iter().for_each(|s| free[s.index] = true);
    }
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME_FEATURE
}

/// `t` as a strip: a facet over the mouth, in or near the drill, with each
/// vertex on a low or a high edge that has one height and one radius.
fn strip<'a>(index: usize, t: &'a Triangle, at: [f64; 2], mouth: f64, drill: f64) -> Option<Strip<'a>> {
    let r = steep_radii(t, at[0], at[1], 1.0)?;
    let z = [t.a.z, t.b.z, t.c.z];
    let (lo, hi) = (low(t), top(t));
    if hi - lo <= 2.0 * SAME_FEATURE || lo < mouth - SAME_FEATURE || nearest(t, at[0], at[1]) >= 1.05 * drill {
        return None;
    }
    let edge = |level: f64| {
        let on: Vec<f64> = z.iter().zip(r).filter(|(z, _)| same(**z, level)).map(|(_, r)| r).collect();
        let round = on.iter().all(|r| same(*r, on[0]));
        round.then(|| (on.len(), [level, on.iter().sum::<f64>() / on.len() as f64]))
    };
    let ((n, low), (m, high)) = (edge(lo)?, edge(hi)?);
    (n + m == 3).then_some(Strip { index, facet: t, low, high })
}

/// Whether `facets` close the full circle about the axis `at`.
fn goes_round(facets: &[&Triangle], at: [f64; 2]) -> bool {
    use std::f64::consts::{PI, TAU};
    let mut spans = Vec::with_capacity(facets.len());
    for t in facets {
        let angle = |p: Point3| (p.y - at[1]).atan2(p.x - at[0]);
        let first = angle(t.a);
        let turn = |p: Point3| (angle(p) - first + PI).rem_euclid(TAU) - PI;
        let (b, c) = (turn(t.b), turn(t.c));
        let (lo, hi) = (b.min(c).min(0.0), b.max(c).max(0.0));
        if hi - lo >= PI {
            return false;
        }
        let start = (first + lo).rem_euclid(TAU);
        spans.push((start, start + hi - lo));
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(start, mut end)) = spans.first() else { return false };
    for (lo, hi) in spans {
        if lo > end + SAME_ANGLE {
            return false;
        }
        end = end.max(hi);
    }
    end >= start + TAU - SAME_ANGLE
}

/// The least distance in plan from the axis `at` to the part of `t` at or over
/// `z`; infinite when there is none.
fn nearest_above(t: &Triangle, at: [f64; 2], z: f64) -> f64 {
    let mut kept = Vec::with_capacity(4);
    for (a, b) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
        if a.z >= z {
            kept.push(a);
        }
        if (a.z >= z) != (b.z >= z) {
            let s = ((z - a.z) / (b.z - a.z)).clamp(0.0, 1.0);
            kept.push(Point3::new(a.x + s * (b.x - a.x), a.y + s * (b.y - a.y), z));
        }
    }
    kept.iter().zip(kept.iter().cycle().skip(1)).map(|(a, b)| edge_distance(*a, *b, at[0], at[1])).fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
#[path = "tap_mouth_tests.rs"]
mod tests;
