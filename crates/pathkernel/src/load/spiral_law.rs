//! The ring levels of the Offset rings spiral (#3933): the step from one
//! level to the next one out holds the load's contact angle on the
//! tightest round stretch of the level, so the levels crowd near a small
//! core and open to the load width on straight walls.
//! Provenance: the constant-engagement law for a circular tool path inside
//! a circular cleared boundary (Stori & Wright 2000, "Constant engagement
//! tool path generation for convex geometries", J. Manuf. Systems 19(3)):
//! a circle of radius `m` about a path point at radius `q` meets a wall of
//! radius `R` at `cos t = (R^2 - q^2 - m^2) / (2 q m)`, held at the angle
//! that a straight wall `ae` deep reads on the same circle, `cos t0 =
//! (r - ae) / m`; the circle is the read rim of the stage's engagement law
//! (`law.rs`), so the law and the read agree. The levels are offsets of the
//! cutter-centre area (Held 1991). The curvature window, the corner rule
//! and the floor are ours (the held #3933 design). No vendor material
//! consulted.

use super::rings::geo;
use crate::verdict::Refusal;
use crate::{Point2, Region};

/// A level vertex that turns more than this (radians, about 15 degrees) is
/// a corner, not a round stretch: the law does not read it (a sharp corner
/// has no radius; the stage's load read names it).
const CORNER: f64 = 0.26;
/// The curvature of a level is read over windows of this share of the tool
/// radius, so that a micron vertex step does not read as a tight arc.
const WINDOW_PER_R: f64 = 0.5;
/// No step is smaller than this share of the load width: out of a point
/// core the law asks for steps near zero.
pub(super) const FLOOR_SHARE: f64 = 0.15;
/// A step that would leave the last level closer to the wall than this
/// share of the step splits the rest in two instead.
const SLIVER_SHARE: f64 = 0.2;
/// On a round stretch the law aims at this share of the load: a raster
/// read sees a curved wall a few percent heavier than the law's circle.
const CURVED_AIM: f64 = 0.92;
/// The core level stands this far in from the deepest point of the area:
/// as far as the law's step out of it is this share of the load width (at
/// most the caller's share of the tool radius, below 1 so that the core lap
/// still reaches over all that is inside it).
const CORE_STEP_SHARE: f64 = 0.5;
/// Bisection rounds for the core radius and for the deepest point.
const BISECT: usize = 40;
const DEPTH_BISECT: usize = 24;
/// The most levels (the Prime Directive: never hang).
const MAX_LEVELS: usize = 4000;

/// Why no level set is made: the caller cuts the rings one by one.
pub(super) const LAW_NO_DEPTH: &str = "the deepest point of the area is not found";
pub(super) const LAW_TOO_MANY: &str = "the engagement law asks for more levels than the stage makes";

/// The depths (mm in from the edge of `center`, ascending from 0) of the
/// spiral's levels for the load width `ae` and the tool radius `r`, read on
/// the rim `rim`, with the core at most `core_max` (mm) in from the deepest
/// point. `Ok(Err(why))` when the law gives no level set.
pub(super) fn law_depths(center: &Region, ae: f64, (r, rim): (f64, f64), core_max: f64) -> Result<Result<Vec<f64>, &'static str>, Refusal> {
    let Some((lo, hi)) = center.bounds() else { return Ok(Err(LAW_NO_DEPTH)) };
    // The deepest point: the last depth of the `ae` tiling that stands,
    // then bisected to the depth where the area goes.
    let diag = (hi.x - lo.x).hypot(hi.y - lo.y);
    let cap = (diag / ae + 10.0).clamp(16.0, MAX_LEVELS as f64) as usize;
    let mut stands: Option<f64> = None;
    for k in 0..=cap {
        let d = k as f64 * ae;
        if geo(center.offset(-d))?.is_empty() {
            break;
        }
        stands = Some(d);
    }
    let Some(mut stands) = stands else { return Ok(Err(LAW_NO_DEPTH)) };
    let mut gone = stands + ae;
    if !geo(center.offset(-gone))?.is_empty() {
        return Ok(Err(LAW_NO_DEPTH));
    }
    for _ in 0..DEPTH_BISECT {
        let mid = 0.5 * (stands + gone);
        if geo(center.offset(-mid))?.is_empty() {
            gone = mid;
        } else {
            stands = mid;
        }
    }
    let mut d = (stands - core_radius((r, rim), ae, core_max)).max(0.0);
    let mut level = if d <= 0.0 { center.clone() } else { geo(center.offset(-d))? };
    if level.is_empty() {
        (d, level) = (0.0, center.clone());
    }
    let mut out = vec![d];
    for _ in 0..MAX_LEVELS {
        if d <= 0.0 {
            out.reverse();
            // Where the first level in is in pieces (two lobes), a joined
            // level stands between it and the wall (#4852): the spiral of
            // the joined level ends on the wall ring's seam.
            if let Some(&first) = out.get(1)
                && geo(center.offset(-first))?.loops().len() > 1
                && let Some(j) = joined_depth(center, first)?
            {
                out.insert(1, j);
            }
            return Ok(Ok(out));
        }
        let s = law_step(tightest(&level, WINDOW_PER_R * r), (r, rim), ae).max(FLOOR_SHARE * ae);
        d = if d - s <= 0.0 {
            0.0
        } else if d - s < SLIVER_SHARE * s {
            0.5 * d
        } else {
            d - s
        };
        level = if d <= 0.0 { center.clone() } else { geo(center.offset(-d))? };
        out.push(d);
    }
    Ok(Err(LAW_TOO_MANY))
}

/// How far in from the deepest point the core level stands: the least path
/// radius whose law step is [`CORE_STEP_SHARE`] of the width, at most
/// `most`.
fn core_radius((r, rim): (f64, f64), ae: f64, most: f64) -> f64 {
    let (mut lo, mut hi) = (0.0f64, most.clamp(0.0, r));
    if law_step(hi, (r, rim), ae) < CORE_STEP_SHARE * ae {
        return hi;
    }
    for _ in 0..BISECT {
        let mid = 0.5 * (lo + hi);
        if law_step(mid, (r, rim), ae) >= CORE_STEP_SHARE * ae {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// The step out from a path of radius `p` (mm; infinite for a straight
/// one) that holds the contact angle of the load width `ae` for a tool of
/// radius `r`, read on the rim `rim`: the next path's radius `q` sees the
/// wall that the path left, `R = p + r`, at the straight wall's angle
/// `t0`, so `q = -m cos t0 + sqrt(R^2 - m^2 sin^2 t0)`. The spiral climbs
/// one step a turn, so its heading leans into the wall by `atan(s / (2 pi
/// q))`; the angle held is `t0` less that lean (three rounds of the fixed
/// point). Never more than `ae`.
pub(super) fn law_step(p: f64, (r, rim): (f64, f64), ae: f64) -> f64 {
    if !p.is_finite() || p > 1e6 {
        return ae;
    }
    let t0 = ((r - CURVED_AIM * ae) / rim).clamp(-1.0, 1.0).acos();
    let p = p.max(0.0);
    let wall = p + r;
    let (mut s, mut lean) = (ae, 0.0f64);
    for _ in 0..3 {
        let c = (t0 - lean).max(0.0).cos();
        let q = -rim * c + (wall * wall - rim * rim * (1.0 - c * c)).max(0.0).sqrt();
        s = (q - p).clamp(0.0, ae);
        lean = (s / (std::f64::consts::TAU * q.max(1e-9))).atan();
    }
    s
}

/// The depth of a joined level (#4852) between the wall (depth 0) and the
/// first level in, at `first`, where that level is in two or more pieces:
/// half of `first`, at most three quarters of the depth where the area
/// splits (found by bisection). `None` when no such level stands as one
/// piece. Both steps (wall to joined, joined to the pieces) are less than
/// `first`, so they hold the load; the spiral of the joined level then ends
/// on the wall ring's seam.
pub(super) fn joined_depth(center: &Region, first: f64) -> Result<Option<f64>, Refusal> {
    if !(first.is_finite() && first > 0.0) {
        return Ok(None);
    }
    let (mut one, mut split) = (0.0f64, first);
    for _ in 0..DEPTH_BISECT {
        let mid = 0.5 * (one + split);
        if geo(center.offset(-mid))?.loops().len() == 1 {
            one = mid;
        } else {
            split = mid;
        }
    }
    let d = (0.5 * first).min(0.75 * one);
    if d <= 0.0 || geo(center.offset(-d))?.loops().len() != 1 {
        return Ok(None);
    }
    Ok(Some(d))
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The tightest radius (mm) of the round stretches of `level` that turn
/// into the area (convex: the material that the next level out cuts lies
/// outside the turn), read over windows of arc length `window`; a window
/// that holds a corner is not read. Infinite when no stretch turns.
fn tightest(level: &Region, window: f64) -> f64 {
    let mut best = f64::INFINITY;
    for l in level.loops() {
        let pts = l.points();
        let n = pts.len();
        if n < 3 {
            continue;
        }
        let turn: Vec<f64> = (0..n)
            .map(|i| {
                let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
                let (ux, uy, vx, vy) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
                (ux * vy - uy * vx).atan2(ux * vx + uy * vy)
            })
            .collect();
        let len: Vec<f64> = (0..n).map(|i| dist(pts[i], pts[(i + 1) % n])).collect();
        let total: f64 = len.iter().sum();
        if total.is_nan() || total <= 0.0 {
            continue;
        }
        let span = window.min(total);
        for i in 0..n {
            let (mut run, mut bend, mut j, mut corner) = (0.0f64, 0.0f64, i, false);
            for _ in 0..n {
                run += len[j];
                j = (j + 1) % n;
                if run >= span {
                    break;
                }
                corner |= turn[j].abs() > CORNER;
                bend += turn[j];
            }
            if !corner && bend > 1e-9 {
                best = best.min(run / bend);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::law_step;

    /// The law's two ends: a straight path steps the full load width; a
    /// path round a small core steps less, and the step grows with the
    /// radius toward the width.
    #[test]
    fn the_step_is_the_load_width_on_a_straight_wall_and_less_round_a_core() {
        let (r, ae) = ((2.0, 2.0), 1.0);
        assert!((law_step(f64::INFINITY, r, ae) - ae).abs() < 1e-12);
        let (s1, s5, s50) = (law_step(1.0, r, ae), law_step(5.0, r, ae), law_step(50.0, r, ae));
        assert!(s1 < s5 && s5 < s50 && s50 < ae, "{s1} {s5} {s50}");
        // A path of radius 1 against the wall of radius 3 that it left, held
        // at the 60-degree contact of a 25 % load: q = -1 + sqrt(9 - 3) on a
        // circle, a little less on the spiral's climbing heading.
        let circle = 6.0f64.sqrt() - 2.0;
        assert!(s1 < circle && s1 > 0.8 * circle, "{s1} vs {circle}");
        assert!(law_step(1.0, (2.0, 2.05), ae) < s1, "a rim outside the tool steps less");
    }
}
