//! Where a lifted shell's cut goes down through air (#10235): the proofs that
//! [`super::shell_walk`] asks before a feed goes down steeper than its ramp
//! angle. Each is sufficient, never an estimate: a miss costs a ramp in air,
//! never a dive into stock.
//!
//! Provenance: this crate's own disc proof (`plunge_law`) and its own
//! standing stock (`rest_standing`). No vendor material.

use super::level_ctx::LevelCtx;
use super::rest_standing::{lift, standing};

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::plunge_law;

/// Height slack (mm).
const EPS: f64 = 1e-9;

fn dist(a: Point2, b: Point2) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// The lowest height, `zq` or more, that the whole tool disc at `q` is
/// proved clear down to: by the feeds posted, or by the stock that stands
/// there now where the run knows it. `top` where nothing is proved.
pub(super) fn clear_down_to(b: &PathBuilder, lvl: &LevelCtx, q: Point2, zq: f64, top: f64) -> f64 {
    let r = lvl.p.tool_diameter * 0.5;
    let clear = |z: f64| plunge_law::disc_cleared(b.moves(), q, z, r);
    if zq >= top - EPS || clear(zq) {
        return zq;
    }
    let mut heights: Vec<f64> = b
        .moves()
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .map(|m| m.from.z.max(m.to.z))
        .filter(|&z| z > zq && z < top)
        .collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let i = heights.partition_point(|&z| !clear(z));
    let cut = heights.get(i).copied().unwrap_or(top);
    let known = lvl.rest.is_some() && lvl.now.is_some();
    if known { cut.min(standing(b, lvl, &[q], 0.0, zq)) } else { cut }
}

/// Is the tool's whole sweep `a -> e` clear of stock down to `z`: by the
/// stock that stands there now where the run knows it, or by the feeds
/// posted? The second is `plunge_law::disc_cleared`'s proof read over the
/// sweep, with the grid's own pitch to spare, and on the tool's shape: each
/// grid point lies so near a chord at or below `z` that a ball or bull nose
/// left no cusp there. A miss costs a ramp in air, never a dive.
pub(super) fn open(b: &PathBuilder, lvl: &LevelCtx, a: Point2, e: Point2, z: f64) -> bool {
    const TOL: f64 = 0.01;
    /// The most a cusp may stand in the way (mm).
    const CUSP: f64 = 0.02;
    if lvl.rest.is_some() && lvl.now.is_some() && standing(b, lvl, &[a, e], 0.0, z) <= z + EPS {
        return true;
    }
    let (r, len) = (lvl.p.tool_diameter * 0.5, dist(a, e));
    let k = lvl.p.links.approach.tool_corner.clamp(0.0, r);
    let pitch = 0.1 * r;
    let spare = pitch * std::f64::consts::FRAC_1_SQRT_2;
    if !(r - spare - TOL > 0.0 && len.is_finite() && z.is_finite()) {
        return false;
    }
    // How far off its axis the tool cuts to `h` over its tip.
    let room = |h: f64| if h < k { r - k + (k * k - (k - h) * (k - h)).sqrt() } else { r };
    let mid = Point2::new((a.x + e.x) * 0.5, (a.y + e.y) * 0.5);
    let cuts: Vec<(Point2, Point2)> = b
        .moves()
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.from.z.min(m.to.z) <= z + EPS)
        .flat_map(|m| m.segments3(TOL))
        .filter(|(p, q)| p.z.max(q.z) <= z + EPS)
        .map(|(p, q)| (Point2::new(p.x, p.y), Point2::new(q.x, q.y)))
        .filter(|&(p, q)| dist(mid, near(p, q, mid)) <= 2.0 * r + len * 0.5)
        .collect();
    let (ux, uy) = if len > 0.0 { ((e.x - a.x) / len, (e.y - a.y) / len) } else { (1.0, 0.0) };
    let n = |span: f64| (span / pitch).ceil() as i32;
    !cuts.is_empty()
        && (-n(r + spare)..=n(len + r + spare)).all(|i| {
            (-n(r + spare)..=n(r + spare)).all(|j| {
                let (s, t) = (f64::from(i) * pitch, f64::from(j) * pitch);
                let p = Point2::new(a.x + ux * s - uy * t, a.y + uy * s + ux * t);
                // A grid point past the rim stands on the rim: the nearest
                // point of a convex sweep moves no two points further apart.
                let c = near(a, e, p);
                let d = dist(c, p);
                let f = if d > r { r / d } else { 1.0 };
                let p = Point2::new(c.x + (p.x - c.x) * f, c.y + (p.y - c.y) * f);
                let reach = room(lift(lvl, (d.min(r) - spare).max(0.0)) + CUSP) - spare - TOL;
                d > r + spare || cuts.iter().any(|&(u, v)| dist(p, near(u, v, p)) <= reach)
            })
        })
}

/// The point of the segment `a -> e` nearest to `q`.
fn near(a: Point2, e: Point2, q: Point2) -> Point2 {
    let (dx, dy) = (e.x - a.x, e.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + dx * t, a.y + dy * t)
}
