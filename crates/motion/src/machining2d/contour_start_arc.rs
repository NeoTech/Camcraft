//! The start of a ring that an arc entry goes down on, in the middle of a straight side along X or Y (#8273). The entry is tangent to the first
//! cut, so only there it posts as one G18 or G19 arc. On a corner arc of the ring it has no standard plane and posts as many short chords.
//!
//! [`crate::approach::Approach::arc_side`] asks for the start and says which side. This module only offers it, where the side has room for the
//! whole lead at each end and for the arc. It does not know the stock. The caller makes the path with and without it, and compares them
//! ([`crate::ways_down`]).
//!
//! Provenance: first principles - the tangent of a straight side, and the planes G17, G18 and G19 of RS-274. No vendor material consulted.

use crate::entry_arc::seg_dir;
use crate::geo2d::Point2;

use super::arcs::Seg;
use super::contour::ContourParams;
use super::contour_start::start_at;
use super::fillet::Legal;
use super::fillet_tally::FilletTally;
use super::lead_fit::{both_fit, reseat, segs_hold, slack};
use super::ring::{Ring, dist};
use super::tab_bridge::keep_cut;

/// The most sides that are tried, the longest first.
const MOST_SIDES: usize = 24;

/// The length in the plane of the arc that goes down one stepdown.
fn arc_length(p: &ContourParams) -> f64 {
    let drop = p.stepdown.min(p.clearance_z - p.bottom_z);
    (drop * (2.0 * p.links.approach.arc_nominal(p.tool_diameter).max(drop) - drop)).sqrt()
}

/// The direction `d` is so near an axis that the arc entry turns onto it: over the length of the arc it leaves the axis by no more than the
/// tolerance (`entry_arc::axis_snap`).
fn along_an_axis(d: Point2, p: &ContourParams) -> bool {
    let (dx, dy) = (d.x.abs(), d.y.abs());
    let long = dx.hypot(dy);
    long > 0.0 && long.is_finite() && dx.min(dy) * arc_length(p) <= p.tolerance * long
}

/// The ring from `pts` goes down on one arc: along an axis and with room for it, and for the lead at each end.
fn on_one_arc(pts: Vec<Point2>, p: &ContourParams, legal: &Legal) -> bool {
    let ring = Ring::new(pts);
    let Some((poly, walk, e, lead, _)) = keep_cut(&ring, (0.0, ring.len), p, legal, &mut Vec::new(), &mut FilletTally::default()) else {
        return false;
    };
    let Some(dir) = lead.first().or(walk.first()).and_then(|s| seg_dir(e, s)) else { return false };
    let back = arc_length(p) / dir.x.hypot(dir.y);
    let start = Point2::new(e.x - dir.x * back, e.y - dir.y * back);
    along_an_axis(dir, p) && segs_hold(legal, e, &[Seg::Line(vec![start])], slack(p)) && both_fit(&walk, &poly, p, 1.0, legal)
}

/// `pts` restarted in the middle of the side that [`crate::approach::Approach::arc_side`] asks for. `None` keeps the start: none is asked for,
/// the ring goes down on one arc already, or it has no such side.
pub(super) fn on_a_straight_side(pts: &[Point2], p: &ContourParams, legal: &Legal) -> Option<Vec<Point2>> {
    let nth = usize::from(p.links.approach.arc_side).checked_sub(1)?;
    // Where the lead has no room at all, the ring starts on another side already (`reseat`).
    let old = reseat(pts, p, legal, &mut Vec::new()).unwrap_or_else(|| pts.to_vec());
    if on_one_arc(old, p, legal) {
        return None;
    }
    let n = pts.len();
    let side = |i: usize| (pts[i], pts[(i + 1) % n]);
    let straight = |i: &usize| { let (a, b) = side(*i); along_an_axis(Point2::new(b.x - a.x, b.y - a.y), p) };
    let mut sides: Vec<(usize, f64)> = (0..n).filter(straight).map(|i| (i, dist(side(i).0, side(i).1))).collect();
    sides.sort_by(|a, b| b.1.total_cmp(&a.1));
    // The middle keeps the coordinate that the two ends have in common exact.
    let middle = |(i, _): (usize, f64)| { let (a, b) = side(i); start_at(pts, Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)) };
    sides.into_iter().take(MOST_SIDES).map(middle).filter(|start| on_one_arc(start.clone(), p, legal)).nth(nth)
}
