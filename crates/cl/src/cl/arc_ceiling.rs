//! The largest radius an arc may have (#10285), the other end of the arc
//! floor ([`super::arc_floor`]).
//!
//! Provenance: original; elementary plane geometry (the bow of an arc over
//! its chord), and the word format of the published RS-274 programming
//! manuals (an eight-digit word with three decimals).
//!
//! A program states the centre of an arc in millimetres with three
//! decimals. An eight-digit word ends at 99999.999, so a radius over
//! [`ARC_RADIUS_MAX`] has no centre words that a control can be trusted to
//! read. The bow of such an arc over a chord of 28 mm is under one
//! micrometre, so the arc is a row of a few chords that no output can tell
//! from it:
//! - the path builder gives those chords ([`flat_walk`]);
//! - an arc that comes from elsewhere (a stored path, an outside stream) is
//!   refused by name before a post script sees it ([`arc_refusal`]).

use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::arc_floor::{arc_under_floor, ARC_FLOOR_CHORD};
use super::moves::Move;
use super::plane::ArcPlane;

/// The largest radius (mm) of an arc in a program: 100 m, one step past
/// the largest eight-digit word with three decimals.
pub const ARC_RADIUS_MAX: f64 = 100_000.0;

/// The most chords that stand in for one arc: a chord of over 100 m. An arc
/// that needs more stays an arc, and [`arc_refusal`] names it.
const MAX_CHORDS: f64 = 4096.0;

/// The in-plane radius at the start or at the end, whichever is larger.
/// `center` is in the word order of `plane`.
fn radius(from: Point3, to: Point3, center: Point2, plane: ArcPlane) -> f64 {
    let (cu, cv) = plane.center_uv(center);
    let at = |p: Point3| {
        let (u, v, _) = plane.uvw(p);
        (u - cu).hypot(v - cv)
    };
    at(from).max(at(to))
}

/// Why a program cannot state the arc from `from` to `to` about `center`
/// (word order of `plane`): its radius is over [`ARC_RADIUS_MAX`], or it is
/// no number. `None` for every other arc.
#[must_use]
pub fn arc_refusal(from: Point3, to: Point3, center: Point2, plane: ArcPlane) -> Option<String> {
    let r = radius(from, to, center, plane);
    (r.is_nan() || r > ARC_RADIUS_MAX).then(|| {
        let size = if r.is_finite() { format!("{:.0} m", r / 1000.0) } else { "no number".to_string() };
        format!("the radius of the arc is {size}, and a program can state up to {:.0} m", ARC_RADIUS_MAX / 1000.0)
    })
}

/// [`arc_refusal`] for a move: `None` for a move with no arc.
#[must_use]
pub fn move_refusal(m: &Move) -> Option<String> {
    m.arc.and_then(|a| arc_refusal(m.from, m.to, a.center, a.plane))
}

/// The ends of the straight moves that stand in for an arc, or `None` where
/// the arc stays. One straight move is an arc with no in-plane motion, with
/// a center that is no number, or under the floor ([`arc_under_floor`]). An
/// arc over the ceiling that turns half a circle or less is its chords, each
/// with a bow of at most one micrometre; the last ends on `to`. The long way
/// round such a circle stays an arc and is refused later ([`arc_refusal`]):
/// nothing here can say what it was meant to be.
pub(super) fn flat_walk(from: Point3, to: Point3, center: Point2, ccw: bool, plane: ArcPlane) -> Option<Vec<Point3>> {
    let ((u0, v0, w0), (u1, v1, w1), (cu, cv)) = (plane.uvw(from), plane.uvw(to), plane.center_uv(center));
    let arcable = (u0 != u1 || v0 != v1) && cu.is_finite() && cv.is_finite();
    if !arcable || arc_under_floor(from, to, center, ccw, plane) {
        return Some(vec![to]);
    }
    let r = radius(from, to, center, plane);
    let (du, dv) = (u1 - u0, v1 - v0);
    // The centre of the short way round stands left of a counter-clockwise
    // chord and right of a clockwise one.
    let short = (du * (cv - v0) - dv * (cu - u0) > 0.0) == ccw;
    if r.is_nan() || r <= ARC_RADIUS_MAX || !short {
        return None;
    }
    let bow = (du * du + dv * dv) / (8.0 * r);
    let n = (bow / ARC_FLOOR_CHORD).sqrt().ceil().max(1.0);
    if n > MAX_CHORDS {
        return None;
    }
    // So flat an arc is a parabola over its chord, on the side away from
    // the centre: right of travel for a counter-clockwise arc.
    let height = (if ccw { 4.0 * bow } else { -4.0 * bow }) / du.hypot(dv);
    let at = |k: usize| {
        let f = k as f64 / n;
        let h = height * f * (1.0 - f);
        plane.point(u0 + du * f + dv * h, v0 + dv * f - du * h, w0 + (w1 - w0) * f)
    };
    Some((1..n as usize).map(at).chain([to]).collect())
}
