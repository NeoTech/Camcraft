//! #8658: a 2D Contour beside a "Do not touch" item keeps the flat turns of its helixes
//! only where the job without them makes the same path but for the turns, and says no less.
//!
//! A turn goes nowhere where the tool does not go on the rest of the path
//! (`contour_avoid_flat_turn`), but what reads the path after the turns are laid can
//! answer them: the laws of the job, and a step that plans again (`clear_of_cuts`,
//! #10214, reads the turns of the chains before it). So a job that made a turn runs once
//! more without the turns. The turns stay only where its path is that path with the
//! turns put in ([`only_turns`]), and it has no refusal, finding or note that the other
//! run does not have. Else the answer of the other run is the answer.
//!
//! This is round all of [`member::run_job`]: what another rule decides there, it decides
//! for each of the two runs. A job with no turn is not made again. A cancelled job stays
//! cancelled.
//!
//! The job gives each of its plans the [`FlatTurns`] of the run, on whatever thread the
//! plan is made (the chains of a sketch are planned on more than one). They say whether
//! a turn was made. The path does not: that of a tilted plane has no arcs.
//!
//! Provenance: our own rule; no vendor material consulted.

use super::*;
use crate::cl::Move;
use crate::machining2d::FlatTurns;

type Made = Result<(Toolpath, Vec<Warning>), GenError>;

/// Run a job of [`collect_job`]. It names no `World`, so it can run on a worker thread.
///
/// # Errors
/// The refusal of [`member::run_job`], of the job without the flat turns where it was made.
pub fn run_job(job: GenJob) -> Made {
    #[cfg(test)]
    let made = |job| tests::heard(member::run_job(job));
    #[cfg(not(test))]
    let made = member::run_job;
    settled(job, made)
}

/// `run` on `job`, or `run` on it without the flat turns.
fn settled(job: GenJob, run: impl Fn(GenJob) -> Made) -> Made {
    if job.avoid.is_none() || !matches!(job.params, OpParams::Contour { .. }) {
        return run(job);
    }
    let turns = FlatTurns::default();
    let again = with(job.clone(), &FlatTurns::none());
    let ours = run(with(job, &turns));
    if !turns.any() || matches!(ours, Err(GenError::Cancelled)) {
        return ours;
    }
    let main = run(again);
    match (&ours, &main) {
        (Ok(o), Ok(m)) if only_turns(&o.0, &m.0) && nothing_new(o, m) => ours,
        _ => main,
    }
}

/// `job` with `turns` for each path that it makes.
fn with(mut job: GenJob, turns: &FlatTurns) -> GenJob {
    if let Some(alone) = job.alone.as_mut() {
        alone.flat_turns = turns.clone();
    }
    job.flat_turns = turns.clone();
    job
}

/// Whether `ours` is `main` with flat turns put in, move for move and in its order, and
/// is the same in all else but the notes (which [`nothing_new`] reads).
fn only_turns(ours: &Toolpath, main: &Toolpath) -> bool {
    let rest = Toolpath { moves: main.moves.clone(), notes: main.notes.clone(), ..ours.clone() };
    let (mut at, mut next) = (0, 0);
    while let Some(m) = ours.moves.get(at) {
        if main.moves.get(next) == Some(m) {
            (at, next) = (at + 1, next + 1);
        } else if at > 0 && is_turn(&ours.moves[at - 1..]) {
            at += 2;
        } else {
            return false;
        }
    }
    next == main.moves.len() && rest == *main
}

/// Whether `moves` are a landing of a helix and our flat turn on it: two arcs that are the
/// helix's own move but for their ends, flat where it ends, out from that point and back.
fn is_turn(moves: &[Move]) -> bool {
    let [land, out, back, ..] = moves else { return false };
    let flat = |m: &Move| *m == Move { from: m.from, to: m.to, ..*land } && m.from.z == land.to.z && m.to.z == land.to.z;
    land.arc.is_some_and(|a| a.plane.is_xy()) && land.from.z > land.to.z
        && flat(out) && flat(back) && out.from == land.to && back.from == out.to && back.to == land.to
}

/// Whether each finding and each note of `ours` is one of `lines` too.
fn nothing_new(ours: &(Toolpath, Vec<Warning>), lines: &(Toolpath, Vec<Warning>)) -> bool {
    let mut left: Vec<&Warning> = lines.1.iter().collect();
    let found = ours.1.iter().all(|w| {
        let at = left.iter().position(|v| same((w, &ours.0), (v, &lines.0)));
        at.map(|at| left.swap_remove(at)).is_some()
    });
    found && ours.0.notes.iter().all(|n| lines.0.notes.contains(n))
}

/// Whether two findings say the same of the same moves. An arc for some lines gives the
/// later moves other numbers.
fn same((w, ours): (&Warning, &Toolpath), (v, lines): (&Warning, &Toolpath)) -> bool {
    let moves = |w: &Warning, t: &Toolpath| verify::moves_named(w).map(|at| at.map(|at| t.moves.get(at).copied()));
    let (a, b) = (moves(w, ours), moves(v, lines));
    a == b && !a.contains(&Some(None)) && said(w).is_some_and(|s| said(v) == Some(s))
}

/// What a finding says, without the numbers of its moves.
fn said(w: &Warning) -> Option<serde_json::Value> {
    let mut v = serde_json::to_value(w).ok()?;
    for fields in v.as_object_mut()?.values_mut().filter_map(serde_json::Value::as_object_mut) {
        fields.remove("at");
        fields.remove("moves");
    }
    Some(v)
}

#[cfg(test)]
#[path = "flat_turn_choice_tests.rs"]
mod tests;
