//! #9241: a 2D ring arc that stands past the wall by more than the
//! verifier reads as clean posts as the lines of its own vertices.
//!
//! The sided fit (`arc_side`) keeps each vertex of a run on the part's
//! side of its arc, and bounds how far the arc stands off each chord at
//! the fit tolerance, 0.01 mm. That is the verifier's whole gouge
//! allowance. Where the arc's centre lies on the area's side (a hollow of
//! the wall), the arc bows off its chords toward the wall. The solid law
//! sweeps an arc as chords of 0.002 mm sagitta, each widened by that
//! much, so it convicts an arc from about 0.008 mm past the wall: on the
//! issue's boss an arc 0.0091 mm past the wall held the program, though
//! each line of the same ring is clean.
//!
//! The walls are not known here, only the walk and the area. A chord of
//! the walk is a move that the plan proved, so an arc is read by what it
//! adds to its chords: its bow off each chord that has the area on the
//! side of the arc's centre, on top of the chord's own depth where the
//! chord can be one of a round join (the area's offset chords its joins,
//! up to 0.005 mm inside the true offset). An arc past [`WALL_BUDGET`]
//! goes back to lines, and the path's arc note counts it with the arcs
//! that "could not be proved inside the cutter-centre area".
//!
//! No line may be past the wall at a point by more than the arc that it
//! replaces. A chord between two vertices that are on the arc's circle
//! or inside it lies inside the circle: its line is nowhere nearer the
//! wall than the arc. A chord with a vertex past the circle is nearer,
//! beside that vertex. So the two chords at EVERY vertex past the circle
//! stay a piece of the arc of `main`, on to the next vertex on the
//! circle each way, and the arc goes back to lines round those pieces
//! only. The rule asks nothing about the wall there: that needs the wall
//! itself, which the fit does not have.
//!
//! "On the circle" is to 1e-6 mm ([`VERTEX_PAST`]), the lattice on which
//! path and mesh coordinates stand, and each radius is read from the
//! centre as the path has it, on that lattice. An arc is read at the
//! larger of its two end radii, so a piece can stand up to 1e-6 mm
//! farther out than the arc of `main`; the rule says nothing under that.
//!
//! #9276 had two weaker forms. The first compared the arc's largest bow
//! with its farthest vertex, two different spots: its lines were
//! 0.0020 mm past a wall where the arc was 0.0002 mm past it (job
//! `24032-1`). The second let a line through a vertex past the circle
//! where no chord of a round join is near, because an edge of the area's
//! offset follows the wall. It does so only to the slope of the wall: the
//! part is cut 1e-6 mm above the level, so on a wall that leans away from
//! the tool by `s` mm for each mm up, the edge stands about `s` x 1e-6 mm
//! past the wall at the level. Where the arc was inside the wall its
//! lines were deeper by that much (2.2e-6 mm in job `62512-0`, 7.6e-5 mm
//! on a flat cone).
//!
//! An arc keeps the decision of `main` as a whole, and the check of the
//! posted program still rules on it, as on every arc that stays:
//!
//! - where a chord over the budget is in such a piece (lines would not
//!   take its bow away);
//! - where it stands off a chord that has the area on the other side
//!   than its centre. Such a chord is not read. Round a boss the arc
//!   stands off its chords away from the wall, and a line would cut
//!   deeper than it does;
//! - where one of its chords lies past its circle, and where a vertex
//!   stands as far past its circle as the arc bows past a chord. These
//!   two are kept from the first form and are on the safe side.
//!
//! The side of the area is read chord by chord. The fit reads it on the
//! first chord of a run that has one, and a run can have chords with the
//! area on the other side.
//!
//! Provenance: the sagitta of a circular segment (elementary plane
//! geometry); the bounds are measured on our own verifier
//! (`camcraft_sim::verify::solid`). No vendor material consulted.

use crate::cl::lattice;
use crate::geo2d::Point2;

use super::super::arcs::Seg;
use super::ring_arc_main::line_for_arc;

/// The most an arc may bow off a chord toward the wall, in mm. The
/// verifier's allowance is 0.010 mm; its solid law widens an arc's
/// chords by 0.002 mm, and 0.001 mm is kept for the rounding of a posted
/// arc centre (three decimals in mm). What is left is this.
pub(super) const WALL_BUDGET: f64 = 0.007;

/// The largest sagitta, on the circle of the offset's radius, of a chord
/// that is read as a chord of a round join, in mm. The area's offset
/// chords its joins at 0.005 mm; a chord past this is a straight edge.
pub(super) const JOIN_SAG_MAX: f64 = 0.006;

/// How far a vertex may stand past the circle of an arc and still be on
/// it, in mm: the lattice of a path coordinate, under which two paths do
/// not differ.
pub(super) const VERTEX_PAST: f64 = 1e-6;

/// The radial stock to leave from which no arc is read, in mm. A fitted
/// arc bows at most the fit tolerance (0.01 mm) off its chords, on top
/// of a chord's own 0.005 mm at a round join, and the verifier reads the
/// wall itself, so a leave of this much holds the bow. The app's scoped
/// salt (`stamp_9241`) reads this same bound.
pub const RING_BOW_LEAVE: f64 = 0.02;

/// The sine of the least turn that is read as a turn: far above the
/// rounding noise of collinear points (1e-12), far under the turn of a
/// join chord that can cut 0.0001 mm (0.01 rad at a 3 mm tool).
const TURN_SIN: f64 = 1e-6;

/// A run of the walk that the sided fit made arcs of, and what its arcs
/// are read with.
pub(super) struct Walk<'a> {
    pub run: &'a [Point2],
    /// The side of the area that the fit read: left of travel when true.
    pub side: bool,
    /// The side of the area at each chord of `run` that has one. The fit
    /// read `side` on the first of them; a chord that has the other is
    /// read by its own.
    pub sides: &'a [Option<bool>],
    /// The radius of the area's offset.
    pub rho: f64,
    /// The walk's points on each side of `run`, where it has them.
    pub ends: (Option<Point2>, Option<Point2>),
}

/// `segs`, the sided fit of `w.run`, with each arc that bows past
/// [`WALL_BUDGET`] put back as the lines of its own vertices, round the
/// pieces of it that stay ([`bows_past`]). `held` counts the arcs put
/// back; `vertex` gets the index of each vertex of such an arc, and
/// whether it is one of the arc's two ends. A vertex inside it is no
/// corner of the plan: a corner arc there (`blend_turns`) would leave
/// stock that the fitted arc did not.
pub(super) fn proved(w: &Walk<'_>, segs: Vec<Seg>, held: &mut usize, vertex: &mut dyn FnMut(usize, bool)) -> Vec<Seg> {
    let run = w.run;
    let mut out = Vec::with_capacity(segs.len());
    let mut at = 0usize;
    for seg in segs {
        match &seg {
            Seg::Line(qs) => at += qs.len(),
            Seg::Arc { center, ccw, to } => {
                let Some(end) = run.iter().skip(at + 1).position(|q| q == to).map(|k| at + 1 + k) else {
                    // The arc's vertices are not known: nothing to read
                    // it with, and nothing to walk in its place.
                    out.push(seg);
                    continue;
                };
                let start = at;
                at = end;
                if let Some(line) = bows_past(w, (start, end), *center, *ccw) {
                    let mut k = start;
                    while k < end {
                        // One line for a chord that goes back; one arc to the end of a piece that stays.
                        let piece = line.iter().skip(k - start).position(|l| *l).unwrap_or(end - k);
                        k += piece.max(1);
                        if let (0, Some(p), Some(q)) = (piece, run.get(k - 1), run.get(k)) {
                            line_for_arc(*p, *q, *center, *ccw);
                        }
                        out.extend(run.get(k).map(|q| if piece == 0 { Seg::Line(vec![*q]) } else { Seg::Arc { center: *center, ccw: *ccw, to: *q } }));
                    }
                    (start..=end).for_each(|k| vertex(k, k == start || k == end));
                    *held += 1;
                    continue;
                }
            }
        }
        out.push(seg);
    }
    out
}

/// Whether the arc about `c` over `run[from..=to]` goes back to lines,
/// and then which of its chords do (the others stay pieces of the arc):
/// on a chord that has the area on its centre's side, the chord's own
/// depth and the arc's bow come to more than [`WALL_BUDGET`], and none
/// of the module's limits keeps the arc. A sum that is not a number is
/// past the budget, and every chord goes back.
fn bows_past(w: &Walk<'_>, (from, to): (usize, usize), c: Point2, ccw: bool) -> Option<Vec<bool>> {
    let run = w.run;
    // Each radius is read as the path has it: the centre on the lattice,
    // the vertices as they are.
    let c = Point2::new(lattice(c.x), lattice(c.y));
    let off = |p: Point2| (p.x - c.x).hypot(p.y - c.y);
    let all = Some(vec![true; to.saturating_sub(from)]);
    let (Some(&a), Some(&b)) = (run.get(from), run.get(to)) else {
        return all;
    };
    // The control and the verifier read the larger of the two end radii;
    // a vertex is past the circle from the smaller one.
    let (r, least) = (off(a).max(off(b)), off(a).min(off(b)));
    let at = |i: usize| run.get(i).copied();
    let prev = |i: usize| if i == 0 { w.ends.0 } else { at(i - 1) };
    let next = |i: usize| at(i + 1).or(if i + 1 == run.len() { w.ends.1 } else { None });
    // The largest bow of a chord that is past the budget, and how far
    // the vertices of the chords that are read stand past the circle.
    let (mut past, mut out) = (f64::NEG_INFINITY, 0.0_f64);
    // The chords that go back to lines, and those over the budget.
    let (mut line, mut over) = (vec![true; to - from], vec![false; to - from]);
    for i in from..to {
        let (Some(p), Some(q)) = (at(i), at(i + 1)) else {
            return all;
        };
        let area_left = w.sides.get(i).copied().flatten().unwrap_or(w.side);
        // How far the arc stands off the chord, away from its centre.
        let bow = r - seg_dist(c, p, q);
        if bow.is_nan() {
            return all;
        }
        if ccw != area_left {
            // The centre on the wall's side: the arc stands off this
            // chord away from the wall, and a line would cut deeper.
            if bow > VERTEX_PAST {
                return None;
            }
            continue;
        }
        // A chord that lies past the circle: the line is the deeper one.
        if bow < -VERTEX_PAST {
            return None;
        }
        // A vertex past the circle: the line could be the deeper cut
        // beside it, so the chord stays a piece of the arc.
        let beyond = off(p).max(off(q)) - least;
        out = out.max(beyond);
        line[i - from] = beyond <= VERTEX_PAST;
        let turns = toward_wall(prev(i), p, Some(q), area_left) || toward_wall(Some(p), q, next(i + 1), area_left);
        if bow + if turns { join_depth(p, q, w.rho) } else { 0.0 } > WALL_BUDGET {
            past = past.max(bow);
            over[i - from] = true;
        }
    }
    // A piece of the arc ends on a vertex of its circle: it grows to the
    // next one each way (the arc's own ends are such vertices).
    let on = |k: usize| at(k).is_none_or(|v| (off(v) - least).abs() <= VERTEX_PAST);
    for i in 1..line.len() {
        if !line[i - 1] && line[i] && !on(from + i) {
            line[i] = false;
        }
    }
    for i in (1..line.len()).rev() {
        if !line[i] && line[i - 1] && !on(from + i) {
            line[i - 1] = false;
        }
    }
    // The lines take the bow away only where each chord over the budget
    // is one of them; and the two limits of the first form.
    (out < past && over.iter().zip(&line).all(|(o, l)| !o || *l)).then_some(line)
}

/// How far the chord `p` - `q` can stand inside the true offset as a
/// chord of a round join of radius `rho`: its sagitta there, or nothing
/// where that is over [`JOIN_SAG_MAX`] (a straight edge). A radius or a
/// length that gives no number is read at the bound.
fn join_depth(p: Point2, q: Point2, rho: f64) -> f64 {
    let half = 0.5 * (q.x - p.x).hypot(q.y - p.y);
    let sag = rho - (rho * rho - half * half).sqrt();
    if rho.is_nan() || rho <= 0.0 || half.is_nan() {
        JOIN_SAG_MAX
    } else if sag <= JOIN_SAG_MAX {
        sag
    } else {
        0.0
    }
}

/// Whether the walk `u` - `v` - `w` turns toward the wall at `v`, the
/// side that is not the area's. A point that is missing, or a step with
/// no length, is read as such a turn.
fn toward_wall(u: Option<Point2>, v: Point2, w: Option<Point2>, area_left: bool) -> bool {
    let (Some(u), Some(w)) = (u, w) else {
        return true;
    };
    let (d1, d2) = ((v.x - u.x, v.y - u.y), (w.x - v.x, w.y - v.y));
    let (l1, l2) = (d1.0.hypot(d1.1), d2.0.hypot(d2.1));
    let sin = (d1.0 * d2.1 - d1.1 * d2.0) / (l1 * l2);
    if !sin.is_finite() {
        return true;
    }
    // A left turn has a positive sine; the wall is on the right when the
    // area is on the left.
    if area_left { sin < -TURN_SIN } else { sin > TURN_SIN }
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - dx * t).hypot(p.y - a.y - dy * t)
}

#[cfg(test)]
#[path = "arc_wall_bow_tests.rs"]
mod tests;
