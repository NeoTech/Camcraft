//! The upright-first law's least-lean search and its easing ([`super`]),
//! split from it along the search seam (the 400-line law).
//!
//! Provenance: moved verbatim from `upright_tilt.rs`; our own search.

use std::f64::consts::TAU;

use crate::geometry::Point3;

use super::{pose_of, COARSE, RATE, RES, SPOKES};

/// The least lean over the spokes, tried from the bearing `from` round:
/// each later spoke searches only below the best so far.
pub(super) fn least_over_spokes(c: Point3, clear: &impl Fn(Point3, [f64; 3]) -> bool, cap: f64, from: f64) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for m in 0..SPOKES {
        let b = from + m as f64 * TAU / SPOKES as f64;
        let bound = best.map_or(cap, |(t, _)| t - RES);
        if bound <= 0.0 {
            break;
        }
        if let Some(t) = least_on(c, b, 0.0, bound, clear) {
            best = Some((t, b));
        }
    }
    best
}

/// The least lean on bearing `b` above `from` (a lean known to touch)
/// and at most `cap` that clears, to [`RES`]: a coarse climb, then a
/// bisection between the last touch and the first clear.
pub(super) fn least_on(c: Point3, b: f64, from: f64, cap: f64, clear: &impl Fn(Point3, [f64; 3]) -> bool) -> Option<f64> {
    let (mut lo, mut hi) = (from, (from + COARSE).min(cap));
    while !clear(c, pose_of(hi, b)) {
        if hi >= cap {
            return None;
        }
        (lo, hi) = (hi, (hi + COARSE).min(cap));
    }
    while hi - lo > RES {
        let mid = 0.5 * (lo + hi);
        if clear(c, pose_of(mid, b)) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(hi)
}

/// Raise every lean so it falls at most [`RATE`] per mm toward its
/// neighbours, both ways along the run.
pub(super) fn ease(s: &[f64], theta: &mut [f64]) {
    for k in 1..theta.len() {
        theta[k] = theta[k].max(theta[k - 1] - RATE * (s[k] - s[k - 1]));
    }
    for k in (1..theta.len()).rev() {
        theta[k - 1] = theta[k - 1].max(theta[k] - RATE * (s[k] - s[k - 1]));
    }
}

/// Carry the nearest defined bearing into the stations with none.
pub(super) fn fill_gaps(b: &mut [f64]) {
    let mut last = f64::NAN;
    for x in b.iter_mut() {
        if x.is_nan() {
            *x = last;
        } else {
            last = *x;
        }
    }
    let mut next = f64::NAN;
    for x in b.iter_mut().rev() {
        if x.is_nan() {
            *x = next;
        } else {
            next = *x;
        }
    }
}
