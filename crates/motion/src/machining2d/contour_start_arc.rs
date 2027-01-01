//! The automatic start of a ring that an arc entry goes down on (#8273): the middle of a straight side along X or Y. The entry is tangent to
//! the first cut, so only there it posts as one G18 or G19 arc. On a corner arc of the ring it has no standard plane and posts as many short
//! chords, on each level.
//!
//! - The side must have room for the whole lead at each end, and for the arc over it. Else the start stays where it was.
//! - A start where the arc is along an axis already, and has room, stays too. So does one where the tool goes down over air, and would go down
//!   over stock at the side.
//! - A tool that does not cut at its centre goes to a side only where its way down there is over air, and in a bore its start stays. So it keeps
//!   each job that it has.
//! - A job with tabs keeps its start on each level, so that the levels over the tabs and the ones with them start at one place.
//! - With the level link Keep down the tool goes down on the ring itself, where the middle of a side has no room for an arc. So the start stays.
//!
//! Provenance: first principles - the tangent of a straight side, and the planes G17, G18 and G19 of RS-274. No vendor material consulted.

use crate::entry::Entry3D;
use crate::entry_arc::seg_dir;
use crate::geo2d::Point2;
use crate::links::Link;

use super::arcs::Seg;
use super::contour::{ContourParams, Lead, Side};
use super::contour_start::start_at;
use super::fillet::Legal;
use super::fillet_tally::FilletTally;
use super::lead_fit::{both_fit, reseat, segs_hold, slack};
use super::ring::{Ring, dist};
use super::tab_bridge::keep_cut;

/// The most sides that are tried, the longest first.
const MOST_SIDES: usize = 24;

/// Does the first descent, or the one between two levels, go down on a vertical arc beside the ring? Outside with no lead-in it does not.
fn on_an_arc(p: &ContourParams) -> bool {
    let arc = p.entry == Entry3D::Arc || p.links.transition == Some(Entry3D::Arc);
    arc && p.tab_count == 0 && p.links.level != Link::KeepDown && (p.side == Side::Inside || p.lead != Lead::None)
}

/// The most length that an arc of the job can have in the plane. Its radius grows to the drop of a level. In a bore the first level goes down from
/// the plunge height over the stock. A lower one keeps that radius, and the tool steps down to it (#8537), so it can be a full quarter turn.
fn arc_length(p: &ContourParams) -> f64 {
    let a = &p.links.approach;
    let nominal = a.arc_nominal(p.tool_diameter);
    if p.side == Side::Inside {
        return nominal.max(p.stepdown.max(p.entry_top() - p.first_cut_z()) + a.plunge_height);
    }
    let drop = p.stepdown.min(p.clearance_z - p.bottom_z);
    (drop * (2.0 * nominal.max(drop) - drop)).sqrt()
}

/// The direction `d` is so near an axis that the arc entry turns onto it: over the length of the arc it leaves the axis by no more than the
/// tolerance (`entry_arc::axis_snap`).
fn along_an_axis(d: Point2, p: &ContourParams) -> bool {
    let (dx, dy) = (d.x.abs(), d.y.abs());
    let long = dx.hypot(dy);
    long > 0.0 && long.is_finite() && dx.min(dy) * arc_length(p) <= p.tolerance * long
}

/// A ring with its leads, as the generator plans them (`tab_bridge::keep_cut`).
struct Way {
    poly: Vec<Point2>,
    walk: Vec<Seg>,
    /// Where the arc ends, and its direction there: that of the lead-in with its extension, or of the first cut where there is none.
    end: (Point2, Point2),
}

fn way(pts: Vec<Point2>, p: &ContourParams, legal: &Legal) -> Option<Way> {
    let ring = Ring::new(pts);
    let (poly, walk, e, lead, _) = keep_cut(&ring, (0.0, ring.len), p, legal, &mut Vec::new(), &mut FilletTally::default())?;
    let end = (e, seg_dir(e, lead.first().or(walk.first())?)?);
    Some(Way { poly, walk, end })
}

/// The farthest point that the arc can start at.
fn arc_start((e, dir): (Point2, Point2), p: &ContourParams) -> Point2 {
    let back = arc_length(p) / dir.x.hypot(dir.y);
    Point2::new(e.x - dir.x * back, e.y - dir.y * back)
}

/// The arc to `end` has room.
fn has_room(end: (Point2, Point2), p: &ContourParams, legal: &Legal) -> bool {
    segs_hold(legal, end.0, &[Seg::Line(vec![arc_start(end, p)])], slack(p))
}

/// Each place where an arc to `end` can start, back from the end itself. The arc of a smaller step is shorter, and that of a tight place too.
fn drops(end: (Point2, Point2), p: &ContourParams) -> impl Iterator<Item = Point2> {
    let (e, s) = (end.0, arc_start(end, p));
    let n = ((dist(s, e) / (0.1 * p.tool_diameter)).ceil() as usize).clamp(1, 100);
    (0..=n).map(move |k| {
        let u = k as f64 / n as f64;
        Point2::new(e.x + (s.x - e.x) * u, e.y + (s.y - e.y) * u)
    })
}

/// The arc to `end` is along an axis and has room.
fn is_one_arc(end: (Point2, Point2), p: &ContourParams, legal: &Legal) -> bool {
    along_an_axis(end.1, p) && has_room(end, p, legal)
}

/// May the way down go from the one at `now` to the arc to `end`? The tool does not go down over stock where it goes down over air now: not to an
/// arc, and not at the lead-in, where the first level of another entry can go straight down. A tool that may not plunge goes over air only: over
/// stock the drop is refused at one start and not at another one, and a job that it has must stay.
fn may_go(now: (Point2, Point2), end: (Point2, Point2), p: &ContourParams, legal: &Legal) -> bool {
    let air = |q: Point2| !p.over_stock(q);
    if !p.links.approach.center_cutting {
        return drops(end, p).all(air);
    }
    let arc_now = if has_room(now, p, legal) { air(arc_start(now, p)) } else { drops(now, p).any(air) };
    (air(arc_start(end, p)) || !arc_now) && (p.entry == Entry3D::Arc || air(end.0) || !air(now.0))
}

/// `pts` restarted for an arc entry. `None` keeps the start.
pub(super) fn on_a_straight_side(pts: &[Point2], p: &ContourParams, legal: &Legal) -> Option<Vec<Point2>> {
    let n = pts.len();
    if n < 3 || !on_an_arc(p) {
        return None;
    }
    // In a bore an arc that finds no room is refused for a tool that may not plunge, over air too.
    if p.side == Side::Inside && !p.links.approach.center_cutting {
        return None;
    }
    // Where the lead has no room at all, the ring starts on another side already (`reseat`).
    let old = reseat(pts, p, legal, &mut Vec::new()).unwrap_or_else(|| pts.to_vec());
    let now = way(old, p, legal)?.end;
    if is_one_arc(now, p, legal) {
        return None;
    }
    let side = |i: usize| (pts[i], pts[(i + 1) % n]);
    let straight = |i: &usize| { let (a, b) = side(*i); along_an_axis(Point2::new(b.x - a.x, b.y - a.y), p) };
    let mut sides: Vec<(usize, f64)> = (0..n).filter(straight).map(|i| (i, dist(side(i).0, side(i).1))).collect();
    sides.sort_by(|a, b| b.1.total_cmp(&a.1));
    sides.into_iter().take(MOST_SIDES).find_map(|(i, _)| {
        let (a, b) = side(i);
        // The middle keeps the coordinate that the two ends have in common exact.
        let start = start_at(pts, Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5));
        let Way { poly, walk, end } = way(start.clone(), p, legal)?;
        // A place on the edge of a bore can count as outside of it. Beside a keep-out item the bore is then entered as a wall (`contour_avoid_emit`).
        let in_the_bore = p.side != Side::Inside || legal.region.contains(end.0);
        (in_the_bore && is_one_arc(end, p, legal) && both_fit(&walk, &poly, p, 1.0, legal) && may_go(now, end, p, legal)).then_some(start)
    })
}
