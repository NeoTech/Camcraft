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
//! read. So the arc is a row of chords, one for each 2 mm or more, that stand
//! within [`ARC_CEILING_BOW`] of it:
//! - the path builder gives those chords ([`flat_walk`]);
//! - an arc that comes from elsewhere (a stored path, an outside stream) is
//!   refused by name before a post script sees it ([`arc_refusal`]).

use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::arc_floor::arc_under_floor;
use super::moves::Move;
use super::path::Toolpath;
use super::plane::ArcPlane;

/// The largest radius (mm) of an arc in a program: 100 m, one step past
/// the largest eight-digit word with three decimals.
pub const ARC_RADIUS_MAX: f64 = 100_000.0;

/// The most bow (mm) of a chord that stands in for an arc over the ceiling:
/// 5 nm. The strictest law on a path is the kerf law of the wire (10 nm,
/// `wire_edm::PATH_TOL` of the motion crate, which holds this number to half
/// of its own); the rounding of the chord's ends takes the rest.
pub const ARC_CEILING_BOW: f64 = 5e-6;

/// How far (mm) over the ceiling a radius may read before it is refused: the
/// centre of an arc of just 100 m is rounded to the grid of the path, and to
/// one micrometre in a saved stream.
const REFUSAL_SLACK: f64 = 0.002;

/// The most chords that stand in for one arc: 8 m of an arc of 100 m. An arc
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
/// (word order of `plane`): its radius is over [`ARC_RADIUS_MAX`] by more
/// than a rounding, or it is no number. `None` for every other arc.
#[must_use]
pub fn arc_refusal(from: Point3, to: Point3, center: Point2, plane: ArcPlane) -> Option<String> {
    let r = radius(from, to, center, plane);
    (r.is_nan() || r > ARC_RADIUS_MAX + REFUSAL_SLACK).then(|| {
        let size = if r.is_finite() { format!("{:.0} m", r / 1000.0) } else { "no number".to_string() };
        format!("the radius of the arc is {size}, and a program can state up to {:.0} m", ARC_RADIUS_MAX / 1000.0)
    })
}

/// [`arc_refusal`] for a move: `None` for a move with no arc.
#[must_use]
pub fn move_refusal(m: &Move) -> Option<String> {
    m.arc.and_then(|a| arc_refusal(m.from, m.to, a.center, a.plane))
}

/// Each move of `path` that no program can state, with its index and
/// [`move_refusal`]. The programmed moves of a control-compensated span post
/// in place of the walk, so they count too, at the index of its first move.
pub fn refused_arcs(path: &Toolpath) -> impl Iterator<Item = (usize, String)> + '_ {
    let walk = path.moves.iter().enumerate();
    let spans = path.comps.iter().flat_map(|c| c.programmed.iter().map(|m| (c.first, m)));
    walk.chain(spans).filter_map(|(i, m)| move_refusal(m).map(|why| (i, why)))
}

/// The ends of the straight moves that stand in for an arc, or `None` where
/// the arc stays. One straight move is an arc with no in-plane motion, with
/// a center that is no number, or under the floor ([`arc_under_floor`]). An
/// arc over the ceiling that turns half a circle or less is its chords, each
/// with a bow of at most [`ARC_CEILING_BOW`]; the last ends on `to`. The long
/// way round such a circle stays an arc and is refused later
/// ([`arc_refusal`]): nothing here can say what it was meant to be.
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
    let len = du.hypot(dv);
    let n = (len * len / (8.0 * r * ARC_CEILING_BOW)).sqrt().ceil().max(1.0);
    if n > MAX_CHORDS {
        return None;
    }
    // The height of the circle over its chord, as a product, so that no digit
    // is lost at a large radius. It stands on the side away from the centre:
    // right of travel for a counter-clockwise arc.
    let depth = |x: f64| (r * r - x * x).max(0.0).sqrt();
    let at = |k: usize| {
        let f = k as f64 / n;
        let rise = len * f * (1.0 - f) / (depth(len * (f - 0.5)) + depth(0.5 * len));
        let h = if ccw { rise } else { -rise };
        plane.point(u0 + du * f + dv * h, v0 + dv * f - du * h, w0 + (w1 - w0) * f)
    };
    Some((1..n as usize).map(at).chain([to]).collect())
}
