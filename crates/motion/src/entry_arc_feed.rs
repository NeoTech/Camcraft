//! #9437: cap steep descending parts of an Entry Arc to `plunge_feed`, and
//! detect whether an axis-aligned vertical lead posts as a true G18 / G19 arc.
//!
//! Provenance: basic circular-tangent kinematics (`vz = feed * sin(theta)`)
//! and RS-274 / ISO 6983 G18 / G19 plane semantics; no vendor material.

use crate::cl::ArcPlane;
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::{ArcLead, coord, lattice};

/// How far (mm) the lead's own radius may sit from the radius the
/// builder's actual start reads before the true arc is distrusted: the
/// lattice snaps put the two within a micron; anything wider means the
/// caller stood somewhere the lead was not planned from, and the
/// certified fan is posted instead.
const RADIUS_SLACK: f64 = 1e-4;

/// Cap a descending feed chord to `plunge_feed` when its downward speed
/// component at `feed` would exceed `plunge_feed` (#9437), keeping `feed`
/// on the flatter part of the arc.
pub(super) fn chord_feed(prev: Point3, next: Point3, feed: f64, plunge_feed: f64) -> f64 {
    if !(plunge_feed.is_finite() && plunge_feed > 0.0 && feed.is_finite() && feed > plunge_feed) {
        return feed;
    }
    let dz = prev.z - next.z;
    if !dz.is_finite() || dz <= 0.0 {
        return feed;
    }
    let len = (next.x - prev.x).hypot(next.y - prev.y).hypot(dz);
    if !(len > 0.0 && len.is_finite()) {
        return plunge_feed;
    }
    if feed * (dz / len) > plunge_feed { plunge_feed } else { feed }
}

/// Optional split point on a true vertical arc (`at -> end`, center straight
/// above `end` by `lead.radius`) where its downward slope crosses
/// `plunge_feed / feed` (#9437). Returns `(Some(mid), plunge_feed)` when the
/// steep upper part `at -> mid` must run at `plunge_feed` before `mid -> end`
/// runs at `feed`, or `(None, whole_feed)` when one arc suffices.
pub(super) fn arc_split(at: Point3, lead: &ArcLead, end: Point3, plane: ArcPlane, feed: f64, plunge_feed: f64) -> (Option<Point3>, f64) {
    if !(plunge_feed.is_finite() && plunge_feed > 0.0 && feed.is_finite() && feed > plunge_feed) {
        return (None, feed);
    }
    let r = lead.radius;
    let theta0 = ((end.z + r - at.z) / r).clamp(-1.0, 1.0).acos();
    let ratio = (plunge_feed / feed) * (1.0 - 1e-6);
    let theta_flat = ratio.clamp(0.0, 1.0).asin();
    if theta0 <= theta_flat {
        return (None, feed);
    }
    let s = r * theta_flat.sin();
    let z = lattice(end.z + r * (1.0 - theta_flat.cos()));
    let (ux, uy) = match plane {
        ArcPlane::Xz => ((end.x - at.x).signum(), 0.0),
        ArcPlane::Yz => (0.0, (end.y - at.y).signum()),
        ArcPlane::Xy => return (None, feed),
    };
    let mid = Point3::new(coord(end.x, ux, -s), coord(end.y, uy, -s), z);
    if !(mid.z < at.z && mid.z > end.z) || (mid.x == at.x && mid.y == at.y) || (mid.x == end.x && mid.y == end.y) {
        return (None, plunge_feed);
    }
    (Some(mid), plunge_feed)
}

/// The axis plane, word-order center and G3 sense of the lead's arc
/// from `at` (the lead's start on its top plane) to `end` (the tangent
/// point). `Err(true)`: the plane is oblique; `Err(false)`: the builder
/// does not stand where the lead starts, or the geometry is degenerate
/// - either way the fan is posted.
pub(super) fn true_arc(at: Point3, lead: &ArcLead, end: Point3) -> Result<(ArcPlane, Point2, bool), bool> {
    if at.x != lead.start.x || at.y != lead.start.y {
        return Err(false);
    }
    let plane = match (at.x == end.x, at.y == end.y) {
        (false, true) => ArcPlane::Xz,
        (true, false) => ArcPlane::Yz,
        (true, true) => return Err(false),
        (false, false) => return Err(true),
    };
    // Tangent at the bottom: the center is straight above `end`.
    let c = Point3::new(end.x, end.y, end.z + lead.radius);
    let (cu, cv, _) = plane.uvw(c);
    let (u0, v0, _) = plane.uvw(at);
    let (u1, v1, _) = plane.uvw(end);
    let (a, e) = ((u0 - cu, v0 - cv), (u1 - cu, v1 - cv));
    let ra = a.0.hypot(a.1);
    // At most a quarter turn: the cross product's sign is the sense.
    let cross = a.0 * e.1 - a.1 * e.0;
    let fits = (ra - lead.radius).abs() <= RADIUS_SLACK;
    if !(fits && cross.is_finite() && cross != 0.0) {
        return Err(false);
    }
    Ok((plane, plane.words(c), cross > 0.0))
}
