//! #8738: a 2D Contour beside a "Do not touch" item keeps its new arcs only where the
//! laws of the job say no more of them than of the lines below them.
//!
//! The planner puts the arcs into the finished path by its own rule
//! (`machining2d::NewArcs`). The laws of the job read the path after that: the part,
//! the stock, the fixtures, the items. A law can tell an arc from its lines: an arc in
//! a hole is up to 0.0005 mm deeper, and the gouge allowance is 0.01 mm less the known
//! error of a coarse mesh. So the job runs once more without the new arcs where the
//! first run is refused, or has a finding or a note on a move. The arcs stay only where
//! the second run says the same of the same moves; else its answer is the answer.
//!
//! Where the arcs of the path do not reach the machine as arcs, the job runs once,
//! without the new arcs (`stamp_8738::chorded`): in a tilted plane, and for a post
//! script that can state `linearizeArcs`. There each arc goes to chords of its own
//! after all these steps, up to 0.01 mm deeper than the lines of the wall.
//!
//! A path with nothing to say is not made again. A cancelled job stays cancelled.
//!
//! Provenance: our own rule; no vendor material consulted.

use super::super::*;
use crate::machining2d::NewArcs;

type Made = Result<(Toolpath, Vec<Warning>), GenError>;

/// `run` on `job`, or `run` on it without the new arcs. Each run has its own arcs.
pub(super) fn settled(job: GenJob, run: impl Fn(GenJob) -> Made) -> Made {
    if job.avoid.is_none() || !matches!(job.params, OpParams::Contour { .. }) {
        return run(job);
    }
    if job.chorded {
        return run(with(job, &NewArcs::none()));
    }
    let arcs = NewArcs::default();
    let ours = run(with(job.clone(), &arcs));
    let says = match &ours {
        Err(e) => !matches!(e, GenError::Cancelled),
        Ok((path, found)) => !found.iter().all(is_of_the_plan) || path.notes.iter().any(|n| is_of_a_move(n)),
    };
    if !(arcs.any() && says) {
        return ours;
    }
    let lines = run(with(job, &NewArcs::none()));
    match (&ours, &lines) {
        (Ok(o), Ok(l)) if nothing_new(o, l) => ours,
        _ => lines,
    }
}

/// `job` with `arcs` for each path that it makes.
fn with(mut job: GenJob, arcs: &NewArcs) -> GenJob {
    if let Some(alone) = job.alone.as_mut() {
        alone.new_arcs = arcs.clone();
    }
    job.new_arcs = arcs.clone();
    job
}

/// The findings that say a note of the planner again, at the first cut. The plan is
/// the one with the lines, so both runs have them.
fn is_of_the_plan(w: &Warning) -> bool {
    use Warning as W;
    matches!(w, W::StrategyFallback { .. } | W::EntryNotRecommended { .. } | W::EntryStandIn { .. } | W::PlungeIntoStock { .. } | W::StandInDive { .. })
}

/// Whether a note names a move by its number, or says that no move reaches a carried stock.
fn is_of_a_move(note: &str) -> bool {
    note.starts_with(CARRIED_OUTSIDE_NOTED) || note.split("move ").skip(1).any(|n| n.starts_with(|c: char| c.is_ascii_digit()))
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
#[path = "new_arc_choice_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "new_arc_choice_sketch_tests.rs"]
mod sketch_tests;
