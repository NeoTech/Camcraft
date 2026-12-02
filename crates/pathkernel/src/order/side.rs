//! The start side in the order stage (#4177): Auto resolved in one place,
//! the sense in which the ring index grows (into the area or out to the
//! stock edge), and the side of each curve where the deeper curves lie, so
//! that the direction choice can put the uncut material on the right
//! (climb) or on the left (conventional) of the travel.
//! Provenance: our own design record (`RECOMMENDED.md`, `## #4024`)
//! "Stage 4: Order" and "#3934" (Outside walks from the stock edge, Inside
//! from the part wall); climb milling with the material on the right of a
//! clockwise spindle, as in any machining handbook.

use super::StartSide;
use crate::guide::{Curve, Family, GuideSet, MarkKind};
use crate::region::PlanarRegion;
use crate::{Loop, Point2, to_loops};

/// How far (mm) the side test steps off a curve.
const SIDE_STEP: f64 = 0.01;

/// Auto resolves to Outside when the region reaches a stock edge with air
/// beyond it (the tool can start outside the stock), else to Inside. The
/// stage never selects another guide.
pub(super) fn resolve(p: &PlanarRegion, side: StartSide) -> StartSide {
    match side {
        StartSide::Auto if !p.stock_edge().is_empty() && !p.air().is_empty() => StartSide::Outside,
        StartSide::Auto => StartSide::Inside,
        s => s,
    }
}

/// The mean distance of the points of `curves` to `loops`.
fn mean_to(curves: &[&Curve], loops: &[Loop]) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for c in curves {
        for q in c.pts() {
            sum += to_loops(q.at(), loops);
            n += 1.0;
        }
    }
    if n > 0.0 { sum / n } else { f64::INFINITY }
}

/// True when the order cuts the deeper curves (higher index) first. A
/// single index has no deeper curve: its material is on the wall side, as
/// for a deeper-first walk. Else the index grows outward when the region
/// has a stock edge and the deepest curves lie nearer to it than the first
/// ones (rings round a part); it grows inward otherwise (a pocket). Inside
/// starts at the part wall or in the middle of a pocket; Outside starts at
/// the stock edge or at the pocket wall.
pub(super) fn deeper_first(p: &PlanarRegion, curves: &[Curve], side: StartSide) -> bool {
    let (Some(lo), Some(hi)) = (curves.iter().map(Curve::k).min(), curves.iter().map(Curve::k).max()) else {
        return true;
    };
    if lo == hi {
        return true;
    }
    let at = |k: u32| curves.iter().filter(|c| c.k() == k).collect::<Vec<_>>();
    let outward = !p.stock_edge().is_empty() && mean_to(&at(hi), p.stock_edge()) < mean_to(&at(lo), p.stock_edge());
    (side == StartSide::Outside) == outward
}

/// How much nearer (mm) a point of a ring must be to one set of walls than
/// to the other to lie on the front of that set.
const FRONT_TOL: f64 = 0.01;

/// How far (mm) the distances of the points of a ring to the nearest wall
/// may spread for a level set of all the walls (the polygon offsets of the
/// ring guide keep it to microns).
const LEVEL_TOL: f64 = 0.05;

/// True when a stretch of the ring `c` lies on the front of the walls
/// `own`: some point of it is nearer to them than to the walls `other`.
fn touches(c: &Curve, own: &[Loop], other: &[Loop]) -> bool {
    !own.is_empty() && c.pts().iter().any(|q| to_loops(q.at(), own) + FRONT_TOL < to_loops(q.at(), other))
}

/// True when the ring `c` is a level set of the distance to all the walls
/// `walls`: each of its points is as far from the nearest wall. A ring of
/// the distance to the part walls only (`RingRef::Part`) comes nearer to
/// the stock edge than to the part, and it is not one.
fn level_of_all(c: &Curve, walls: &[Loop]) -> bool {
    let (lo, hi) = c.pts().iter().map(|q| to_loops(q.at(), walls)).fold((f64::INFINITY, 0.0f64), |(lo, hi), d| (lo.min(d), hi.max(d)));
    lo.is_finite() && hi - lo <= LEVEL_TOL
}

/// The sense of each curve in the walk (#4652): true when the walk cuts it
/// after its deeper neighbours (the index falls along the walk), false
/// when it cuts it before them. The start side keeps the meaning of the
/// old ring planner (`level_rings.rs`): Inside starts at the islands or
/// the part, Outside at the outer edge, and the other walls are cut last.
///
/// A closed ring is a loop of a level area: the points at one distance
/// from the walls of the area. Each of its points lies on the front of the
/// walls it is nearest to: the inner walls (the holes of the cutter-centre
/// area: the islands or the part) or the outer edge. A ring wholly on the
/// front of the start side is cut from that side (its index rises along
/// the walk). Each other ring is cut after them, from the deepest back to
/// its wall (its index falls): a ring on the front of the other walls, and
/// a ring where the two fronts meet (a lobe between them). When the walk
/// reaches a lobe, the rings of the start side round it are cut, so the
/// uncut stock of the lobe is outside it, as for the other front. So
/// Inside on a pocket with an island cuts the
/// island ring first and the outer wall last, Outside the other way round,
/// and a pocket without an island cuts its core first for Inside and its
/// outer wall first for Outside.
///
/// Each other curve (an open piece, a row, a helix, a ring of the part walls
/// only) keeps the sense of
/// [`deeper_first`]. Auto on an area without a stock edge keeps the
/// core-first order of the old Auto plan, and a single index keeps
/// [`deeper_first`] (its material is on the wall side).
///
/// A ring field from one set of walls (#4648: `RingRef::Inner` or
/// `RingRef::Outer`, the set has wall rings, `walls`) is the ring set of
/// the old planner for its start side: each curve but a wall ring is cut
/// before its deeper neighbours (its index rises from the start walls),
/// and the wall rings are cut last.
pub(super) fn senses(p: &PlanarRegion, curves: &[Curve], walls: &[bool], asked: StartSide, side: StartSide) -> Vec<bool> {
    if walls.iter().any(|w| *w) {
        return (0..curves.len()).map(|i| walls.get(i).copied().unwrap_or(false)).collect();
    }
    let all = deeper_first(p, curves, side);
    let (lo, hi) = (curves.iter().map(Curve::k).min(), curves.iter().map(Curve::k).max());
    if lo == hi || (asked == StartSide::Auto && p.stock_edge().is_empty()) {
        return vec![all; curves.len()];
    }
    let (inner, outer): (Vec<Loop>, Vec<Loop>) = p.center().loops().iter().cloned().partition(|l| !l.is_ccw());
    let (start, other) = if side == StartSide::Outside { (&outer, &inner) } else { (&inner, &outer) };
    curves
        .iter()
        .map(|c| {
            if c.family() != Family::Ring || !c.closed() || !level_of_all(c, p.center().loops()) {
                return all;
            }
            !(touches(c, start, other) && !touches(c, other, start))
        })
        .collect()
}

/// True when the deeper curves lie on the left of `c` as it runs, `None`
/// when the curve has no such side (a row: its direction is free). A
/// closed ring is a loop of a level area whose inside is deeper: the area
/// is on the left of its loops. An open piece of a ring has the deeper
/// side away from the walls `from` that its field measures: the part
/// walls round a part, the start walls of a field from one set of walls
/// ([`start_walls`]).
pub(super) fn deeper_left(c: &Curve, from: &[Loop]) -> Option<bool> {
    if c.family() == Family::Row {
        return None;
    }
    if c.closed() {
        return Some(true);
    }
    if from.is_empty() {
        return None;
    }
    let pts = c.pts();
    let (mut best, mut at) = (0.0, None);
    for w in pts.windows(2) {
        let (a, b) = (w[0].at(), w[1].at());
        let len = (b.x - a.x).hypot(b.y - a.y);
        if len > best {
            best = len;
            at = Some((a, b, len));
        }
    }
    let (a, b, len) = at?;
    let m = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
    let (nx, ny) = (-(b.y - a.y) / len * SIDE_STEP, (b.x - a.x) / len * SIDE_STEP);
    let left = to_loops(Point2::new(m.x + nx, m.y + ny), from);
    let right = to_loops(Point2::new(m.x - nx, m.y - ny), from);
    (left.is_finite() && right.is_finite() && left != right).then_some(left > right)
}

/// The wall rings of a guide set (#4648, [`MarkKind::Wall`]), one flag
/// for each curve.
pub(super) fn walls(g: &GuideSet) -> Vec<bool> {
    let mut out = vec![false; g.curves().len()];
    for m in g.marks().iter().filter(|m| m.kind() == MarkKind::Wall) {
        if let Some(w) = out.get_mut(m.curve()) {
            *w = true;
        }
    }
    out
}

/// The walls that the rings of `g` measure: for a field from one set of
/// walls (a set with wall rings), the loops of the cutter-centre area that
/// are not wall rings; else the part walls.
pub(super) fn start_walls(p: &PlanarRegion, g: &GuideSet, walls: &[bool]) -> Vec<Loop> {
    let on: Vec<Point2> = g.curves().iter().zip(walls).filter(|(_, w)| **w).filter_map(|(c, _)| c.pts().first().map(|q| q.at())).collect();
    if on.is_empty() {
        return p.part_walls().to_vec();
    }
    p.center().loops().iter().filter(|l| !on.iter().any(|q| to_loops(*q, std::slice::from_ref(*l)) <= WALL_ON)).cloned().collect()
}

/// How near (mm) the first point of a wall ring is to its loop.
const WALL_ON: f64 = 1e-6;
