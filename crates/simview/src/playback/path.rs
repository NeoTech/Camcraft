//! The path of the tool in the 3D playback (#9456): the moves of the program
//! as runs of points, each a rapid or a feed, and each done, in hand or to
//! come at the playhead. A run is on the part as it stands at the playhead:
//! a move that was made at another A index turns with the part. It shows
//! where the tool goes; it judges nothing.
//! Provenance: our own model over the moves of the play seed; a point of an
//! arc is that of `camcraft_sim::cl`'s arc law (`ArcMove::point_at`).

use std::ops::Range;

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::Point3;

use super::{Playback, Turn, point};

/// The most chords of one arc, and the sweep of one chord: a full circle has 48.
const CHORDS: usize = 48;
const STEP: f64 = std::f64::consts::TAU / 48.0;
/// The most chords of a path. A program with more shows the moves about the
/// playhead, and [`Path::note`] says so.
pub const PATH_CHORDS: usize = 6000;
/// Two points nearer than this are one point: a run goes on through them.
const JOINED: f64 = 1e-6;

/// Where a run is to the playhead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The moves before the playhead.
    Done,
    /// The move that the playhead stands on.
    Now,
    /// The moves after it.
    ToCome,
}

/// Moves of one kind and one stage that follow each other: their points
/// from the start of the first to the end of the last, in the work frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub rapid: bool,
    pub stage: Stage,
    pub points: Vec<Point3>,
}

/// The path about one place of the playhead.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub runs: Vec<Run>,
    /// The moves that the runs show.
    pub moves: Range<usize>,
    /// The moves of the program.
    pub total: usize,
}

impl Path {
    /// What to say of a path that does not show each move of the program.
    #[must_use]
    pub fn note(&self) -> Option<String> {
        let (from, to, total) = (self.moves.start + 1, self.moves.end, self.total);
        (self.moves.len() < total).then(|| format!("The path shows the moves {from} to {to} of {total}, about the playhead."))
    }
}

/// The chords that show `mv`: one for a straight move.
fn chords(mv: &Move) -> usize {
    let sweep = mv.arc.map_or(0.0, |arc| arc.radius_sweep(mv.from, mv.to).1);
    // A half circle has 24, also where its sweep is a last digit over the half turn.
    if sweep.is_finite() && sweep > 0.0 { ((sweep / STEP - 1e-9).ceil() as usize).clamp(1, CHORDS) } else { 1 }
}

fn joined(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() <= JOINED && (a.y - b.y).abs() <= JOINED && (a.z - b.z).abs() <= JOINED
}

impl Playback {
    /// The moves about move `at` that [`PATH_CHORDS`] chords show: back from
    /// the playhead for half of them, on for the others, and back again
    /// where the program ends first.
    fn path_moves(&self, at: usize) -> Range<usize> {
        let cost = |i: usize| self.moves.get(i).map_or(1, |(mv, ..)| chords(mv));
        let (mut first, mut last, mut used) = (at, at, 0);
        while first > 0 && used + cost(first - 1) <= PATH_CHORDS / 2 {
            first -= 1;
            used += cost(first);
        }
        while last < self.moves.len() && used + cost(last) <= PATH_CHORDS {
            used += cost(last);
            last += 1;
        }
        while first > 0 && used + cost(first - 1) <= PATH_CHORDS {
            first -= 1;
            used += cost(first);
        }
        first..last
    }

    /// The path of the tool with the playhead on move `at`, or at the end
    /// past the last move. Each point is where the tool tip is in the work
    /// frame, on the part as it stands at move `at`.
    #[must_use]
    pub fn path_at(&self, at: usize) -> Path {
        self.paths.set(self.paths.get() + 1);
        let total = self.moves.len();
        let at = at.min(total);
        let moves = self.path_moves(at);
        let turn_of = |i: usize| self.turns.get(i).or(self.turns.last()).copied().unwrap_or(Turn::NONE);
        let now = turn_of(at);
        let mut runs: Vec<Run> = Vec::new();
        for (i, (mv, ..)) in self.moves.iter().enumerate().take(moves.end).skip(moves.start) {
            let stage = match i.cmp(&at) {
                std::cmp::Ordering::Less => Stage::Done,
                std::cmp::Ordering::Equal => Stage::Now,
                std::cmp::Ordering::Greater => Stage::ToCome,
            };
            let rapid = mv.kind == MoveKind::Rapid;
            let turn = turn_of(i);
            // A move that was made with the part at another index: on the part, as it stands now.
            let place = |p: Point3| if turn == now { p } else { now.to_work(turn.to_part(p)) };
            let n = chords(mv);
            // The two ends as the program states them, not through the arc law.
            let along = |k: usize| match k {
                0 => mv.from,
                k if k == n => mv.to,
                k => point(mv, k as f64 / n as f64),
            };
            let start = place(mv.from);
            match runs.last_mut() {
                Some(run) if run.rapid == rapid && run.stage == stage && run.points.last().is_some_and(|end| joined(*end, start)) => {
                    run.points.extend((1..=n).map(|k| place(along(k))));
                }
                _ => runs.push(Run { rapid, stage, points: (0..=n).map(|k| place(along(k))).collect() }),
            }
        }
        Path { runs, moves, total }
    }

    /// How often [`Playback::path_at`] made a path. The view makes one for a
    /// new picture or a new place of the view, and not for each frame.
    #[must_use]
    pub fn path_builds(&self) -> u32 {
        self.paths.get()
    }
}
