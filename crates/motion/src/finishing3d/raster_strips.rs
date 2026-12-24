//! The floor strips that a raster line's march steps over (#8061).
//!
//! After a run ends, the march looks for the next ground at a stride that
//! doubles from one tolerance up to `4 * delta0` (`march.rs`, 2.25 mm for a
//! 3.175 mm ball at 0.05). Ground narrower than the stride can lie between
//! two of those questions: the floor of a pocket a little wider than the
//! ball, a thin land. The support law answers there, nobody asks, and the
//! strip keeps its stock without a word.
//!
//! [`fill`] looks again, one line at a time, in the gaps the march and the
//! bridges left open:
//!
//! - Each piece of the march stays as it is, bit for bit. A run is only
//!   put between two pieces (or, where the caller permits it, before the
//!   first or after the last), so no cut sample moves.
//! - A gap that `bridge_line` closed (#2431, a hole narrower than the ball)
//!   is no gap here: it is part of a piece.
//! - The questions go through the pass's own ground (`plunge_support`: the
//!   tangency, the exact clearance, the descent column), and a run found is
//!   the pass's own march from there, so it is as safe as any other run.
//! - A run is laid only where the balls at the two ends of its gap leave
//!   more than the tolerance on its ground. A hairline between two facets
//!   of a tessellated valley asks for no plunge.
//!
//! Only the line itself is read, never a neighbour, so the raster window of
//! #7666 marches the same lines to the same runs.
//!
//! Provenance: first principles - a second, uniform sampling of the ground
//! that the first one missed. No vendor material consulted.

use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::grid::SupSet;
use super::raster_bridge::{bridge_line, Piece};
use super::support::closest_pt_tri;

/// The finest stride of the second look, mm: under it a very small
/// tolerance would buy questions, not ground.
const MIN_STRIDE_MM: f64 = 0.01;
/// How far inside a gap the second look starts and ends, mm: past the
/// march's own bisection of a run's end, far under any stride.
const INSET_MM: f64 = 0.002;

/// What a raster pass lends to the second look at one of its lines.
pub(super) struct Look<'a> {
    /// The line's span: the march's own `u` range.
    pub(super) span: (f64, f64),
    /// The unit direction of the line, `u` growing along it.
    pub(super) dir: (f64, f64),
    /// The ball centre's height over the line at `u`, by the pass's ground.
    pub(super) ground: &'a dyn Fn(f64) -> Option<f64>,
    /// The pass's march of the line between two values of `u`.
    pub(super) march: &'a dyn Fn(f64, f64) -> Vec<Piece>,
    /// Look before the first piece and after the last one too.
    pub(super) outer: bool,
    pub(super) r: f64,
    pub(super) tol: f64,
    pub(super) chord: f64,
    pub(super) sups: &'a SupSet,
}

/// `pieces` (one line's, in growing `u`, bridged) with the runs that its
/// march stepped over put between them. Where a run was added the bridge
/// law is asked again, so two runs that one certified feed can join are
/// joined.
pub(super) fn fill(pieces: Vec<Piece>, l: &Look<'_>) -> Vec<Piece> {
    let had = pieces.len();
    let mut out: Vec<Piece> = Vec::with_capacity(had);
    for next in pieces.into_iter().map(Some).chain(std::iter::once(None)) {
        let first = next.as_ref().and_then(|pc| pc.first()).copied();
        if l.outer || (first.is_some() && !out.is_empty()) {
            look(&mut out, first, l);
        }
        out.extend(next);
    }
    if out.len() == had {
        return out;
    }
    bridge_line(out, l.r, l.tol, l.chord, l.sups)
}

/// The second look at one gap: from the last sample in `out` (or the
/// line's start) to `next` (or the line's end).
fn look(out: &mut Vec<Piece>, next: Option<(Point2, f64)>, l: &Look<'_>) {
    let u = |q: Point2| q.x * l.dir.0 + q.y * l.dir.1;
    let first = |pc: &Piece| pc.first().map(|&(q, _)| u(q));
    let last = |pc: &Piece| pc.last().copied();
    let stride = l.tol.max(MIN_STRIDE_MM);
    let to = next.map_or(l.span.1, |(q, _)| u(q)) - INSET_MM;
    // `empty`: the last place on the gap that is known to have no ground.
    let mut empty = out.last().and_then(last).map_or(l.span.0, |(q, _)| u(q)) + INSET_MM;
    // The runs a march found from the last hit on, the nearest one last:
    // the look goes on between them, and never marches a stretch twice.
    let mut found: Vec<Piece> = Vec::new();
    loop {
        let stop = found.last().and_then(first).map_or(to, |s| s - INSET_MM);
        // A stride that no longer moves `u` (a line astronomically far
        // out) ends the look, as it ends the march.
        let at = empty + stride;
        if at > empty && at < stop {
            if (l.ground)(at).is_none() {
                empty = at;
                continue;
            }
            let mut runs = (l.march)(empty, stop);
            if runs.is_empty() {
                empty = at; // the march's own questions missed it: go on
                continue;
            }
            runs.reverse();
            found.append(&mut runs);
        }
        let Some(run) = found.pop() else { return };
        empty = last(&run).map_or(empty, |(q, _)| u(q)).max(empty) + INSET_MM;
        if run.len() > 1 && worth(&run, out.last().and_then(last), next, l) {
            out.push(run);
        }
    }
}

/// Whether the balls at the gap's two ends leave more than the tolerance
/// somewhere on the ground that `run` rests on: read at each sample and
/// halfway between two (a flat strip's march has samples at its ends only).
fn worth(run: &Piece, before: Option<(Point2, f64)>, after: Option<(Point2, f64)>, l: &Look<'_>) -> bool {
    let centre = |(q, cz): (Point2, f64)| Point3::new(q.x, q.y, cz);
    let dist = |a: Point3, b: Point3| (a.x - b.x).hypot(a.y - b.y).hypot(a.z - b.z);
    let left = |c: Point3| {
        let touch = l
            .sups
            .near(c.x, c.y)
            .map(|s| closest_pt_tri(c, &s.tri))
            .min_by(|a, b| dist(*a, c).total_cmp(&dist(*b, c)));
        touch.is_some_and(|t| [before, after].into_iter().flatten().all(|e| dist(t, centre(e)) > l.r + l.tol))
    };
    let half = |a: Point3, b: Point3| Point3::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y), 0.5 * (a.z + b.z));
    run.iter().any(|&s| left(centre(s))) || run.windows(2).any(|w| left(half(centre(w[0]), centre(w[1]))))
}
