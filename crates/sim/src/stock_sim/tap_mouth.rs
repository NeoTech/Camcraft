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
//! at D1 ([`only_lead_in`]). A hole with a second wall inside the drill, also
//! one that no other test reads, stays refused.

use super::tap_bore::{SAME_FEATURE, ThreadWall, edge_distance, nearest, steep_radii, top};
use crate::geometry::{Point3, Triangle};

/// A facet under the wall at D1 that leans more is the floor of the hole or a
/// chamfer at its foot, and no wall: the points of drills lean 0.7 and more.
const FLOOR_LEAN: f64 = 0.6;

/// A gap between two facets of a band that is no gap, radians.
const SAME_ANGLE: f64 = 1e-3;

/// Whether the drill of radius `drill` cuts, above its `tip`, only the thread's
/// own `walls` about the axis `at` and the lead-in of each hole. `mouths` has
/// the top of the wall at D1 of each of `bodies`.
pub(super) fn only_lead_in(bodies: &[&[Triangle]], mouths: &[Option<f64>], at: [f64; 2], walls: &[ThreadWall], drill: f64, tip: f64) -> bool {
    let has = |r: f64| walls.iter().any(|w| w.has(r));
    // A facet of the wall itself. The chord of a coarse one stands inside it.
    let own = |t: &Triangle, near: f64| steep_radii(t, at[0], at[1], 1.0).is_some_and(|r| r.into_iter().all(has)) && has(near);
    bodies.iter().zip(mouths).all(|(facets, mouth)| {
        let free = mouth.map_or_else(Vec::new, |m| lead_in(facets, at, walls, m, drill));
        let foot = facets.iter().filter(|t| own(t, nearest(t, at[0], at[1]))).map(low).fold(f64::INFINITY, f64::min);
        facets.iter().enumerate().all(|(i, t)| {
            let near = nearest(t, at[0], at[1]);
            let level = top(t) - low(t) <= SAME_FEATURE;
            let floor = top(t) <= foot + SAME_FEATURE && steep_radii(t, at[0], at[1], FLOOR_LEAN).is_none();
            near >= drill || top(t) <= tip || level || floor || own(t, near) || free.get(i).copied().unwrap_or(false)
        })
    })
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
            (wider > 0.0 && wider >= opens * rise - SAME_FEATURE && band.iter().all(|s| is_low(s)) && goes_round(&band, at)).then_some((band, wider / rise))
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

/// Whether the facets of `band` close the full circle about the axis `at`.
fn goes_round(band: &[&Strip<'_>], at: [f64; 2]) -> bool {
    use std::f64::consts::{PI, TAU};
    let mut spans = Vec::with_capacity(band.len());
    for s in band {
        let angle = |p: Point3| (p.y - at[1]).atan2(p.x - at[0]);
        let first = angle(s.facet.a);
        let turn = |p: Point3| (angle(p) - first + PI).rem_euclid(TAU) - PI;
        let (b, c) = (turn(s.facet.b), turn(s.facet.c));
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
