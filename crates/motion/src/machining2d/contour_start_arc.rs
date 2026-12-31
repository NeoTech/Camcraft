//! The automatic start of a ring that an arc entry goes down on (#8273): the middle of a straight side along X or Y. The entry is tangent to
//! the first cut, so only there it posts as one G18 or G19 arc. On a corner arc of the ring it has no standard plane and posts as many short
//! chords, on each level.
//!
//! - The side must have room for the whole lead at each end, and for the arc over it. Else the start stays where it was.
//! - A start where the arc is along an axis already stays too, and so does one with its way down over air where that of the side is over stock.
//! - A job with tabs keeps its start on each level, so that the levels over the tabs and the ones with them start at one place.
//! - With the level link Keep down the tool goes down on the ring itself, where the middle of a side has no room for an arc. So the start stays.
//!
//! Provenance: first principles - the tangent of a straight side, and the planes G17, G18 and G19 of RS-274. No vendor material consulted.

use crate::entry::Entry3D;
use crate::entry_arc::seg_dir;
use crate::geo2d::Point2;
use crate::links::Link;

use super::arcs::{Seg, lead_in, walk_tangent};
use super::contour::{ContourParams, Lead, Side, air_side};
use super::contour_start::start_at;
use super::fillet::Legal;
use super::lead_fit::{Walked, both_fit, segs_hold, slack, walked};
use super::ring::dist;

/// The most sides that are tried, the longest first.
const MOST_SIDES: usize = 24;

/// Does the first descent, or the one between two levels, go down on a vertical arc beside the ring? Outside with no lead-in it does not.
fn on_an_arc(p: &ContourParams) -> bool {
    let arc = p.entry == Entry3D::Arc || p.links.transition == Some(Entry3D::Arc);
    arc && p.tab_count == 0 && p.links.level != Link::KeepDown && (p.side == Side::Inside || p.lead != Lead::None)
}

/// The most length that the arc can have in the plane: its radius, which grows to the drop.
fn arc_length(p: &ContourParams) -> f64 {
    p.links.approach.arc_nominal(p.tool_diameter).max(p.stepdown)
}

/// The direction `d` is so near an axis that the arc entry turns onto it: over the length of the arc it leaves the axis by no more than the
/// tolerance (`entry_arc::axis_snap`).
fn along_an_axis(d: Point2, p: &ContourParams) -> bool {
    let (dx, dy) = (d.x.abs(), d.y.abs());
    let long = dx.hypot(dy);
    long > 0.0 && long.is_finite() && dx.min(dy) * arc_length(p) <= p.tolerance * long
}

/// Where the arc ends, and its direction there: that of the lead-in, or of the first cut where there is none.
fn arc_end(at: &Walked, p: &ContourParams) -> Option<(Point2, Point2)> {
    let s = *at.poly.first()?;
    let t = walk_tangent(&at.walk, &at.poly, true);
    let (e, lead) = lead_in(s, t, air_side(t, p.climb), p.lead);
    Some((e, lead.first().and_then(|first| seg_dir(e, first)).unwrap_or(t)))
}

/// The farthest point that the arc can start at.
fn arc_start((e, dir): (Point2, Point2), p: &ContourParams) -> Point2 {
    let back = arc_length(p) / dir.x.hypot(dir.y);
    Point2::new(e.x - dir.x * back, e.y - dir.y * back)
}

/// The whole tool is beside the stock where the arc starts and where it ends.
fn over_air(end: (Point2, Point2), p: &ContourParams) -> bool {
    !p.over_stock(end.0) && !p.over_stock(arc_start(end, p))
}

/// The leads at the start of `at` have room, and so has the arc over the lead-in, which is along an axis.
fn has_room(at: &Walked, end: (Point2, Point2), p: &ContourParams, legal: &Legal) -> bool {
    along_an_axis(end.1, p) && both_fit(&at.walk, &at.poly, p, 1.0, legal) && segs_hold(legal, end.0, &[Seg::Line(vec![arc_start(end, p)])], slack(p))
}

/// `pts` restarted for an arc entry. `None` keeps the start.
pub(super) fn on_a_straight_side(pts: &[Point2], p: &ContourParams, legal: &Legal) -> Option<Vec<Point2>> {
    let n = pts.len();
    if n < 3 || !on_an_arc(p) {
        return None;
    }
    let now = arc_end(&walked(pts.to_vec(), p, legal), p).filter(|(_, dir)| !along_an_axis(*dir, p))?;
    let side = |i: usize| (pts[i], pts[(i + 1) % n]);
    let straight = |i: &usize| { let (a, b) = side(*i); along_an_axis(Point2::new(b.x - a.x, b.y - a.y), p) };
    let mut sides: Vec<(usize, f64)> = (0..n).filter(straight).map(|i| (i, dist(side(i).0, side(i).1))).collect();
    sides.sort_by(|a, b| b.1.total_cmp(&a.1));
    sides.into_iter().take(MOST_SIDES).find_map(|(i, _)| {
        let (a, b) = side(i);
        // The middle keeps the coordinate that the two ends have in common exact.
        let at = walked(start_at(pts, Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)), p, legal);
        let end = arc_end(&at, p)?;
        (has_room(&at, end, p, legal) && (over_air(end, p) || !over_air(now, p))).then_some(at.pts)
    })
}
