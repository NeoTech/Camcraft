//! #9276: a path with ring arcs put back to lines is the path of `main`
//! in every other move, or it is the path of `main`.
//!
//! #9241 puts a ring arc that bows past the wall back to the lines of its
//! vertices (`arc_wall_bow`). Each such line lies inside the arc's circle,
//! so it is no deeper than the arc. But laws that run after the fit read
//! the walk, and with lines in it they can decide in another way:
//!
//! - the crossing law (`arc_cross`) can keep an arc that `main` gives up,
//!   and that arc bows past chords that `main` posts (measured: 0.0049 mm
//!   deeper at a wall point, job `34142-0` of the round-4 comparison);
//! - a corner of blended turns can stay sharp (0.0010 mm, `30306-0`), or
//!   turn on a smaller arc. The arcs that meet there then run on farther
//!   into the corner than on `main`, and one can bow past the wall there
//!   (0.0038 mm, seed 1853 of our own search).
//!
//! No list of such causes is known to be whole. So the rule is a check on
//! the path as it is made ([`moves_for_arcs`]). A path with an arc put
//! back is made a second time with the fit of `main`, and it is posted
//! only where its moves are the moves of `main`, each one equal and in
//! the same order, but for arcs of `main` that are cut as the lines of
//! their own vertices, from the same start to the same end. Its notes
//! are the notes of `main`, but for the count of the fit itself.
//! Everything else is the path of `main`.
//!
//! The rule holds after each later step too. A step that reads or
//! changes the finished path runs under `ring_arc_twin::then`, on both
//! paths; and the application asks `ring_arc_twin` for the path of
//! `main` where it plans again from what it reads on a path.
//!
//! The cost is a second run of the emitter for a path with such an arc,
//! and of no other path. What the keep-out emitter plans before its ring
//! fit is planned once ([`Kept`]).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use crate::cl::{Move, PathBuilder, Toolpath, lattice};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::verify::AvoidSpec;

use super::super::corner_relief::ResolvedRelief;
use super::super::pocket_avoid::{AvoidSource, pocket_avoid_over_once};
use super::super::pocket_avoid_level::LevelPlan;
use super::super::pocket_emit::{PocketWalks, emit_passes_once};
use super::super::{GenError, PocketParams};
use super::arc_proof::ARCS_HELD_NOTE;
use super::arc_wall_bow::VERTEX_PAST;
use super::ring_arc_twin as twin;

/// A line that stands for a part of an arc: its two ends, and the arc's
/// centre and hand as a move has them.
type Chord = ([u64; 6], bool);

/// The lines of one path that stand for parts of arcs.
pub(super) type Chords = HashSet<Chord>;

fn chord(p: Point2, q: Point2, center: Point2, ccw: bool) -> Chord {
    ([p.x, p.y, q.x, q.y, center.x, center.y].map(f64::to_bits), ccw)
}

/// What one thread's run of [`or_main`] knows: whether one runs, whether
/// it runs the fit of `main`, and the lines that the fit put in the place
/// of ring arcs.
#[derive(Default)]
struct Run {
    on: bool,
    main: bool,
    lines: Chords,
}

thread_local! {
    static RUN: RefCell<Run> = RefCell::default();
}

/// Ends a run, also where the emitter panics.
struct End;

impl Drop for End {
    fn drop(&mut self) {
        RUN.take();
    }
}

/// Whether the ring fit is to be the one of `main`: no arc is read.
pub(super) fn main_fit() -> bool {
    RUN.with_borrow(|r| r.main)
}

/// The fit puts the line `p` - `q` in the place of a part of the arc
/// about `center`. Outside a run nobody asks for it.
pub(super) fn line_for_arc(p: Point2, q: Point2, center: Point2, ccw: bool) {
    RUN.with_borrow_mut(|r| {
        if r.on {
            r.lines.insert(chord(p, q, Point2::new(lattice(center.x), lattice(center.y)), ccw));
        }
    });
}

/// The path of `emit`; or, where it put a ring arc back to lines and is
/// not the path with the fit of `main` in every other move, that second
/// path. A call inside a call is the outer one's. A cancelled run stays
/// cancelled.
pub(super) fn or_main(emit: impl Fn() -> Result<Toolpath, GenError>) -> Result<Toolpath, GenError> {
    if RUN.with_borrow(|r| r.on) {
        return emit();
    }
    let _end = End;
    if twin::main_only() {
        RUN.set(Run { on: true, main: true, ..Run::default() });
        return emit();
    }
    RUN.set(Run { on: true, ..Run::default() });
    let ours = emit();
    let lines = RUN.take().lines;
    if lines.is_empty() || matches!(ours, Err(GenError::Cancelled)) {
        return ours;
    }
    RUN.set(Run { on: true, main: true, ..Run::default() });
    let main = emit();
    twin::ours_or_main(ours, main, lines)
}

/// Whether `ours` is `main` but for arcs that are cut as lines of
/// `lines` ([`line_for_arc`]): each move of `ours` is the next move of
/// `main`, equal in all it has, or it is one of a chain that stands for
/// the next move of `main` ([`chain`]). The notes are read apart from
/// this ([`notes_but_fit`]).
pub(super) fn moves_for_arcs(ours: &Toolpath, main: &Toolpath, lines: &Chords) -> bool {
    let mut rest = ours.moves.as_slice();
    for m in &main.moves {
        let n = if rest.first() == Some(m) { Some(1) } else { chain(rest, m, lines) };
        let Some(after) = n.and_then(|n| rest.get(n..)) else {
            return false;
        };
        rest = after;
    }
    let but_moves = |t: &Toolpath| Toolpath { moves: Vec::new(), notes: Vec::new(), ..t.clone() };
    rest.is_empty() && but_moves(ours) == but_moves(main)
}

/// The notes of a path but for the one that counts the arcs which the
/// ring fit gave up: that count is what #9241 changes.
#[must_use]
pub fn notes_but_fit(path: &Toolpath) -> Vec<&str> {
    path.notes.iter().map(String::as_str).filter(|n| !n.starts_with(ARCS_HELD_NOTE)).collect()
}

/// How many moves at the front of `ours` stand for the arc `m` of
/// `main`: lines of `lines` that were put in the place of this arc, and
/// pieces of the arc between them. They run from the start of `m` to its
/// end, on its level and at its feed, each one farther along the arc
/// than the one before, and no end of one is past the arc's circle. So
/// they stay in the span that a corner arc on each side left of it.
fn chain(ours: &[Move], m: &Move, lines: &Chords) -> Option<usize> {
    let arc = m.arc?;
    let xy = |p: Point3| Point2::new(p.x, p.y);
    let off = |p: Point3| (p.x - arc.center.x).hypot(p.y - arc.center.y);
    let angle = |p: Point3| (p.y - arc.center.y).atan2(p.x - arc.center.x);
    let along = |p: Point3| (if arc.ccw { angle(p) - angle(m.from) } else { angle(m.from) - angle(p) }).rem_euclid(std::f64::consts::TAU);
    let reach = off(m.from).max(off(m.to)) + VERTEX_PAST;
    let (mut at, mut piece) = (m.from, false);
    for (k, o) in ours.iter().enumerate() {
        let was_piece = std::mem::replace(&mut piece, o.arc.is_some());
        let stands = match o.arc {
            None => lines.contains(&chord(xy(at), xy(o.to), arc.center, arc.ccw)),
            Some(a) => a == arc && !was_piece,
        };
        let same = *o == Move { from: at, to: o.to, arc: o.arc, ..*m } && o.to.z == at.z;
        if !(stands && same && off(o.to) <= reach && along(at) < along(o.to)) {
            return None;
        }
        if o.to == m.to {
            return Some(k + 1);
        }
        at = o.to;
    }
    None
}

/// The results of one planning step of the first run of [`or_main`], one
/// for each time the step ran.
pub(in super::super) struct Once<T> {
    kept: RefCell<Vec<T>>,
    taken: Cell<usize>,
}

impl<T> Default for Once<T> {
    fn default() -> Self {
        Self { kept: RefCell::default(), taken: Cell::default() }
    }
}

impl<T: Clone> Once<T> {
    /// What `plan` gives; in the run with the fit of `main`, what it gave
    /// at the same turn of the first run. A turn that the first run did
    /// not keep (it was an error, or there was no first run) is planned.
    pub(in super::super) fn get<E>(&self, plan: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        if main_fit() {
            let turn = self.taken.replace(self.taken.get() + 1);
            if let Some(t) = self.kept.borrow().get(turn) {
                return Ok(t.clone());
            }
            return plan();
        }
        let t = plan()?;
        self.kept.borrow_mut().push(t.clone());
        Ok(t)
    }
}

/// What the keep-out emitter plans at each level before its ring fit, for
/// the two runs of one path. The fit comes after it and does not change
/// it, so the second run would plan the same again.
#[derive(Default)]
pub(in super::super) struct Kept {
    /// The keep-out region at the level, and the one of the descent to it.
    pub regions: Once<(Region, Region)>,
    /// The passes of the level, and the path's notes up to them.
    pub plans: Once<(Option<LevelPlan>, Vec<String>)>,
}

/// `pocket_emit::emit_passes_once` under [`or_main`].
pub(in super::super) fn emit_pocket_passes(b: PathBuilder, p: &PocketParams, walks: PocketWalks<'_>) -> Result<Toolpath, GenError> {
    or_main(|| emit_passes_once(b.clone(), p, walks.clone()))
}

/// `pocket_avoid::pocket_avoid_over_once` under [`or_main`].
#[allow(clippy::too_many_arguments)]
pub(in super::super) fn pocket_avoid_over(
    base_center: &Region,
    p: &PocketParams,
    initial_notes: Vec<String>,
    hold_crossings: bool,
    reliefs: &[ResolvedRelief],
    avoid: &AvoidSpec,
    src: AvoidSource<'_>,
) -> Result<Toolpath, GenError> {
    let kept = Kept::default();
    or_main(|| pocket_avoid_over_once(base_center, p, initial_notes.clone(), hold_crossings, reliefs, avoid, src, &kept))
}

#[cfg(test)]
#[path = "ring_arc_main_tests.rs"]
mod tests;
