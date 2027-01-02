//! Arcs in place of short lines in a finished 2D Contour beside a "Do not
//! touch" item (#8664). A piece starts and ends at the item's keep-out, so the
//! arc fitted there touches it, and `safe_walk` posts such an arc as its chords
//! (#8600): a bowed wall was many short lines, though most of it is far from
//! the item.
//!
//! The rule (#8738): the path is made complete first. Then new arcs replace runs
//! of lines in it. So each move of the result is a move of that path, unchanged,
//! or a new arc from one of its vertices to another over a run of its lines
//! ([`holds`] reads that on the result). A lead, a link, a blend, a tab and an arc
//! of the path never change.
//!
//! A new arc is a part of an arc that the ring has there without the items, on the
//! same level ([`RingArcs`]). Where such a part covers fewer lines, a new fit under
//! that arc counts, if it leaves no more stock on the lines than that arc does. So
//! along the wall a new arc leaves no more stock than the path without the items, and
//! no more than the tolerance off its lines. It goes no deeper into the wall than its
//! lines, but for [`DEEPER`]: in a hole with coarse facets the lines stay. It is no
//! nearer to any item than the lines of the cut that it is in ([`gap3`]). Round a
//! corner of the wall the line at an item stays ([`RingArc::free`]).
//!
//! Provenance: elementary circle and chord geometry; no vendor material
//! consulted.

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::ops::Range;

use camcraft_sim::verify::{AVOID_VERIFY_TOL, AvoidSpec};

use crate::cl::{ArcPlane, Move, MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::arc_side::one_sided;
use super::arcs::{Seg, fit_arcs_sided};
use super::contour::ContourParams;
use super::ring::{Ring, dist};

#[path = "contour_avoid_gap3.rs"]
mod gap3;
use gap3::{Cut, Items};
use new_arcs::Beside;
#[path = "contour_new_arc_corners.rs"]
mod wall_corners;
#[path = "contour_new_arcs.rs"]
pub mod new_arcs;

/// What counts as the same distance (mm) between two readings of a wall, at the
/// tolerance `tol`: a hundredth part of it, and no more than a fifth of the
/// rounding of a posted coordinate with 3 decimals.
fn same(tol: f64) -> f64 {
    (tol / 100.0).min(1e-4)
}

/// How much deeper (mm) into the wall than its lines a new arc may go: half of the last
/// digit that a post in mm writes. It does not follow the tolerance of the operation,
/// as the gouge check of the app (0.01 mm) does not follow it.
const DEEPER: f64 = 5e-4;

/// A ring arc with a radius under this many times the distance from the center of the
/// tool to the wall goes round a corner of the wall, sharp or with a small radius.
const CORNER: f64 = 1.25;

/// An arc of a ring that no item cut: its center and way round, and its ends,
/// which tell it from the next arc on the same circle.
#[derive(Clone, Copy, PartialEq)]
struct RingArc {
    center: Point2,
    ccw: bool,
    from: Point2,
    to: Point2,
}

/// The arcs that the rings and the cuts between tabs have without the items, by
/// the chords below them: for each level its height, and the arc or `None`.
#[derive(Default)]
pub(super) struct RingArcs {
    of: HashMap<[u64; 4], Vec<(f64, Option<RingArc>)>>,
    /// Each ring read so far with the arc over each of its chords: a ring is on
    /// many levels.
    read: Vec<(Vec<Point2>, Vec<Option<RingArc>>)>,
    /// The corners of the wall ([`wall_corners`]).
    pub(super) wall: Vec<Point2>,
}

impl RingArcs {
    /// Read the arcs of `poly`, a ring or a cut between two tabs at the height `z`,
    /// before an item cuts it. The contour without items makes the same fit.
    pub(super) fn read(&mut self, z: f64, poly: &[Point2], p: &ContourParams) {
        let known = self.read.iter().position(|(q, _)| q == poly);
        let k = known.unwrap_or_else(|| {
            let mut over = vec![None; poly.len().saturating_sub(1)];
            for (a, e, center, ccw) in arcs_of(poly, p) {
                over[a..e].fill(Some(RingArc { center, ccw, from: poly[a], to: poly[e] }));
            }
            self.read.push((poly.to_vec(), over));
            self.read.len() - 1
        });
        for (w, &arc) in poly.windows(2).zip(&self.read[k].1) {
            self.of.entry(chord(w[0].x, w[0].y, w[1].x, w[1].y)).or_default().push((z, arc));
        }
    }

    /// [`Self::read`] for the whole ring `pts`, from its first point.
    pub(super) fn read_ring(&mut self, z: f64, pts: Vec<Point2>, p: &ContourParams) {
        let ring = Ring::new(pts);
        self.read(z, &ring.arc_between(0.0, ring.len), p);
    }

    /// The arc over the line `m` on its own level. `None` where the ring has a line
    /// there without the items too, or where two rings of the level disagree.
    fn over(&self, m: &Move) -> Option<RingArc> {
        let known = self.of.get(&chord(m.from.x, m.from.y, m.to.x, m.to.y)).filter(|_| flat_line(m))?;
        let mut arcs = known.iter().filter(|(z, _)| *z == m.from.z).map(|(_, arc)| *arc);
        let first = arcs.next()?;
        first.filter(|_| arcs.all(|arc| arc == first))
    }
}

/// The arcs that the contour's own fit has on `poly`: the index of the point where
/// each one starts and ends, its center and its way round.
fn arcs_of<'a>(poly: &'a [Point2], p: &ContourParams) -> impl Iterator<Item = (usize, usize, Point2, bool)> + use<'a> {
    let mut i = 0;
    fit_arcs_sided(poly, p.tolerance, Some(p.climb)).into_iter().filter_map(move |seg| match seg {
        Seg::Line(qs) => {
            i += qs.len();
            None
        }
        Seg::Arc { center, ccw, to } => {
            let a = i;
            i = (a + 1..poly.len()).find(|&k| poly[k] == to)?;
            Some((a, i, center, ccw))
        }
    })
}

fn chord(ax: f64, ay: f64, bx: f64, by: f64) -> [u64; 4] {
    [ax, ay, bx, by].map(f64::to_bits)
}

/// A new arc in the place of the moves `at..end`.
#[derive(PartialEq)]
struct Swap {
    at: usize,
    end: usize,
    arc: Move,
}

/// `path` with parts of the arcs in `rings` in place of runs of its lines, or
/// `path` itself where there is no such run, where the result does not pass
/// ([`passes`]), or where a job asks for the arcs later ([`new_arcs`]).
pub(super) fn refit<'a>(path: Toolpath, rings: &RingArcs, p: &ContourParams, avoid: impl Into<Beside<'a>>) -> Toolpath {
    let avoid = avoid.into();
    #[cfg(test)]
    rule_tests::GIVEN.set(Some(path.clone()));
    if avoid.none_asked() {
        return path;
    }
    let items = Items::of(avoid.spec);
    let mut swaps = Vec::new();
    let mut at = 0;
    while at < path.moves.len() {
        let end = cut_end(&path, at);
        swaps.extend(arcs_on(&path.moves[at..end], at, rings, p, &items).unwrap_or_default());
        at = end.max(at + 1);
    }
    if !swaps.is_empty() && !passes(&path, &splice(&path, &swaps), p, avoid.spec) {
        swaps.clear();
    }
    avoid.or_kept(path, &swaps)
}

/// Whether `next` keeps the rule of this file, and the verifier of the items passes its
/// new arcs. All other moves of `next` are in `path`, and it has read them there.
fn passes(path: &Toolpath, next: &Toolpath, p: &ContourParams, avoid: &AvoidSpec) -> bool {
    let new = || next.moves.iter().filter(|m| m.arc.is_some() && !path.moves.contains(m)).copied().collect();
    let clear = || avoid.hits_named(&Toolpath::new(new()), AVOID_VERIFY_TOL).is_ok_and(|hits| hits.is_empty());
    holds(path, next, p) && clear()
}

/// The end of the lines from move `at` on that are one cut: one height and one
/// feed. A span that the control compensates is no cut here: the post writes other
/// moves there.
fn cut_end(path: &Toolpath, at: usize) -> usize {
    let first = &path.moves[at];
    let free = |i: usize| path.comps.iter().all(|c| i < c.first || i > c.last);
    let more = |i: usize, m: &Move| free(i) && flat_line(m) && m.from.z == first.from.z && m.feed == first.feed;
    at + path.moves[at..].iter().enumerate().take_while(|(k, m)| more(at + k, m)).count()
}

/// The new arcs in `cut`, the lines from move `at` on. `None` when an item cannot
/// be read.
fn arcs_on(cut: &[Move], at: usize, rings: &RingArcs, p: &ContourParams, items: &Items) -> Option<Vec<Swap>> {
    let mut out = Vec::new();
    let mut read: Option<(Vec<Cut>, Vec<f64>)> = None;
    let mut a = 0;
    for run in cut.chunk_by(|m, n| rings.over(m) == rings.over(n)) {
        let arcs = rings.over(&run[0]).map(|ring| {
            let free = ring.free(run, p);
            (ring, parts(ring, &run[free.clone()], a + free.start, p))
        });
        let arcs = arcs.filter(|(_, arcs)| !arcs.is_empty());
        if let Some((ring, arcs)) = arcs {
            if read.is_none() {
                let lines: Vec<Cut> = cut.iter().map(Cut::line).collect();
                let least = items.least(&lines)?;
                read = Some((lines, least));
            }
            let (lines, least) = read.as_ref()?;
            for s in arcs {
                if items.keeps(&Cut::arc(&s.arc, &lines[s.at..s.end], p.tolerance), least)? {
                    out.push(s);
                    continue;
                }
                // Away from the items a shorter part can still be an arc. It is no
                // more than the tolerance off its lines, so over lines that are that
                // much farther than the least gap it is not nearer than that gap.
                let near = items.near(&lines[s.at..s.end], least, p.tolerance)?;
                let mut k = s.at;
                for same in near.chunk_by(|m, n| m == n) {
                    if !same[0] {
                        out.extend(parts(ring, &cut[k..k + same.len()], k, p));
                    }
                    k += same.len();
                }
            }
        }
        a += run.len();
    }
    out.retain(|s| !wall_corners::leaves_more(&rings.wall, &s.arc, &cut[s.at..s.end], p));
    out.iter_mut().for_each(|s| (s.at, s.end) = (s.at + at, s.end + at));
    Some(out)
}

impl RingArc {
    /// Which of the lines `run` under this arc a new arc may replace. Round a corner
    /// of the wall, at an end where an item cuts the ring, the last whole line stays:
    /// it cuts nearer to the wall than an arc, and there that counts past its end too.
    /// (The points of the wall beside a corner are near the center of the arc, so all
    /// of the arc is about as far from them.)
    fn free(&self, run: &[Move], p: &ContourParams) -> Range<usize> {
        let (first, last) = (xy(run[0].from), xy(run[run.len() - 1].to));
        if dist(self.to, self.center) >= CORNER * (0.5 * p.tool_diameter + p.stock_to_leave) {
            return 0..run.len();
        }
        // The cut of an item can leave a short piece of a line.
        let len = |m: &Move| dist(xy(m.from), xy(m.to));
        let half = 0.5 * run.iter().map(len).fold(0.0, f64::max);
        let whole = |m: &Move| len(m) >= half;
        let a = if first == self.from { 0 } else { run.iter().position(whole).map_or(0, |k| k + 1) };
        let e = if last == self.to { run.len() } else { run.iter().rposition(whole).unwrap_or(0) };
        a..e.max(a)
    }
}

/// `ring` over the lines `run` (from line `at` on): its longest part between two
/// vertices on its circle; or, where they cover more lines, the arcs that the
/// contour's own fit finds there. See [`under`].
fn parts(ring: RingArc, run: &[Move], at: usize, p: &ContourParams) -> Vec<Swap> {
    let (radius, same) = (dist(ring.to, ring.center), same(p.tolerance));
    let on = |q: Point3| (dist(xy(q), ring.center) - radius).abs() <= same;
    let ends = run.iter().position(|m| on(m.from)).zip(run.iter().rposition(|m| on(m.to)));
    let swap = |a: usize, e: usize, center| Some(Swap { at: at + a, end: at + e, arc: under(ring, &run[a..e], center, p)? });
    let own: Vec<Swap> = ends.filter(|(a, e)| a < e).and_then(|(a, e)| swap(a, e + 1, ring.center)).into_iter().collect();
    let lines = |v: &[Swap]| v.iter().map(|s| s.end - s.at).sum::<usize>();
    if lines(&own) == run.len() {
        return own;
    }
    let poly = corners(run);
    let fit = arcs_of(&poly, p).filter(|&(.., ccw)| ccw == ring.ccw);
    let fit: Vec<Swap> = fit.filter_map(|(a, e, center, _)| swap(a, e, center)).collect();
    if lines(&fit) > lines(&own) { fit } else { own }
}

/// The arc over `lines` about `center`, or, where that one goes too deep into the wall
/// ([`DEEPER`]), about the nearest center for which it is no deeper than the lines. `None` where
/// there is no such arc, where it leaves more stock than `ring` does on the same
/// lines, or where the builder posts it as a line (its floor for short arcs).
fn under(ring: RingArc, lines: &[Move], center: Point2, p: &ContourParams) -> Option<Move> {
    let (pts, wall_in) = (corners(lines), p.climb != ring.ccw);
    let most = off_lines(ring.center, [dist(ring.to, ring.center); 2], &pts, wall_in).1 + same(p.tolerance);
    let (first, last) = (lines.first()?, lines.last()?);
    let (a, e) = (xy(first.from), xy(last.to));
    let arc = |center: Point2| {
        let mut b = PathBuilder::new(first.from);
        b.push_arc(MoveKind::Feed, last.to, first.feed, center, ring.ccw);
        let left = off_lines(center, [dist(a, center), dist(e, center)], &pts, wall_in).1;
        b.moves().first().copied().filter(|m| left <= most && on_lines(m, lines, p))
    };
    arc(center).or_else(|| arc(one_sided(&pts, a, e, center, wall_in)?.0))
}

/// The ends of the lines `run`, one after the other.
fn corners(run: &[Move]) -> Vec<Point2> {
    run.iter().take(1).map(|m| xy(m.from)).chain(run.iter().map(|m| xy(m.to))).collect()
}

fn xy(p: Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

/// How far (mm) an arc about `c`, with these radii at its ends, stands off the lines
/// through `pts` at the most: into the wall, and away from it. The wall is on the
/// side of `c` for `wall_in` (an outside wall), else on the other side (a hole). A ray
/// from the center meets the arc and the line below it: on a line the distance to the
/// center is least at the foot, or at an end, and most at an end.
fn off_lines(c: Point2, ends: [f64; 2], pts: &[Point2], wall_in: bool) -> (f64, f64) {
    let (mut out, mut inward) = (0.0_f64, 0.0_f64);
    for w in pts.windows(2) {
        let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
        let t = (((c.x - w[0].x) * dx + (c.y - w[0].y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let least = dist(Point2::new(w[0].x + dx * t, w[0].y + dy * t), c);
        out = out.max(ends[0].max(ends[1]) - least);
        inward = inward.max(dist(w[0], c).max(dist(w[1], c)) - ends[0].min(ends[1]));
    }
    if wall_in { (inward, out) } else { (out, inward) }
}

/// `path` with each of `swaps` in it.
fn splice(path: &Toolpath, swaps: &[Swap]) -> Toolpath {
    let moved = |i: usize| i - swaps.iter().filter(|s| s.end <= i).map(|s| s.end - s.at - 1).sum::<usize>();
    let mut next = path.clone();
    for c in &mut next.comps {
        (c.first, c.last) = (moved(c.first), moved(c.last));
    }
    next.moves.clear();
    let mut at = 0;
    for s in swaps {
        next.moves.extend_from_slice(&path.moves[at..s.at]);
        next.moves.push(s.arc);
        at = s.end;
    }
    next.moves.extend_from_slice(&path.moves[at..]);
    next
}

/// The rule on the result: each move of `next` is the next move of `path`,
/// unchanged, or an arc from vertex to vertex of `path` over the run of lines in its
/// place ([`on_lines`]); and each compensated span holds the moves it held.
fn holds(path: &Toolpath, next: &Toolpath, p: &ContourParams) -> bool {
    let mut left = path.moves.as_slice();
    for m in &next.moves {
        let n = if left.first() == Some(m) {
            1
        } else {
            let lines = left.iter().take_while(|l| flat_line(l) && l.feed == m.feed && l.from.z == m.from.z).count();
            match left[..lines].iter().position(|l| l.to == m.to) {
                Some(k) if on_lines(m, &left[..=k], p) => k + 1,
                _ => return false,
            }
        };
        left = &left[n..];
    }
    let spans = |t: &Toolpath| t.comps.iter().map(|c| t.moves.get(c.first..=c.last).map(<[Move]>::to_vec)).collect::<Vec<_>>();
    left.is_empty() && spans(path) == spans(next)
}

/// A straight feed at one height, with no pose of its own.
fn flat_line(m: &Move) -> bool {
    m.kind == MoveKind::Feed && m.arc.is_none() && m.from.z == m.to.z && m.axis.is_none() && m.rotary.is_none()
}

/// Is `m` a flat feed arc over `lines`, from the start of the first one to the end of
/// the last one, no more than [`DEEPER`] into the wall from them, and no more than the
/// tolerance off them on the other side? For climb the wall is right of the travel.
fn on_lines(m: &Move, lines: &[Move], p: &ContourParams) -> bool {
    let (Some(arc), Some(first), Some(last)) = (m.arc, lines.first(), lines.last()) else {
        return false;
    };
    let ends = m.from == first.from && m.to == last.to && m.from.z == m.to.z;
    if !ends || m.kind != MoveKind::Feed || arc.plane != ArcPlane::Xy {
        return false;
    }
    let c = arc.center;
    let dir = if arc.ccw { 1.0 } else { -1.0 };
    let turn = |l: &Move| {
        let (ax, ay, bx, by) = (l.from.x - c.x, l.from.y - c.y, l.to.x - c.x, l.to.y - c.y);
        dir * (ax * by - ay * bx).atan2(ax * bx + ay * by)
    };
    let sweep = (dir * ((m.to.y - c.y).atan2(m.to.x - c.x) - (m.from.y - c.y).atan2(m.from.x - c.x))).rem_euclid(TAU);
    let ends = [dist(xy(m.from), c), dist(xy(m.to), c)];
    let (deep, left) = off_lines(c, ends, &corners(lines), p.climb != arc.ccw);
    deep <= DEEPER.min(p.tolerance) && left <= p.tolerance && (lines.iter().map(turn).sum::<f64>() - sweep).abs() < 1e-6
}

#[cfg(test)]
#[path = "contour_avoid_arcs_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "contour_avoid_arcs_rule_tests.rs"]
mod rule_tests;
