//! #9276: a job whose path has ring arcs put back to lines gives what it
//! gives on `main`, wherever it gives a refusal, a finding or a note that
//! `main` does not have there.
//!
//! The planner has made each path by the rule of `ring_arc_main`: the
//! path of `main` but for lines in the place of ring arcs. The laws of
//! the job read that path after it: the depth and part laws, the
//! fixtures, the "Do not touch" items, the carried stock. A law can tell
//! a line from an arc, so the choice is made here once more, after the
//! last of them.
//!
//! The job runs a second time with the arcs of `main` only where the
//! first run has something to say about a path with such lines. A path
//! with nothing to say has nothing that `main` does not have. A
//! cancelled job stays cancelled.
//!
//! Where the arcs of the path do not reach the machine as arcs, the job is
//! made with the arcs of `main`, once (`stamp_9241::chorded`): in a tilted
//! plane, and for a post script that can state `linearizeArcs`. There each
//! arc goes to chords after all these steps. The chords of a line or of a
//! piece of an arc end at other points than those of the whole arc, and
//! between them the cutter came up to 0.006 mm nearer to the wall than on
//! `main`.
//!
//! Provenance: our own rule; no vendor material consulted.

use super::*;
use crate::operation::carried_stock::{CARRIED_OUTSIDE_DECLARED, CARRIED_OUTSIDE_NOTED};
use crate::machining2d::{notes_but_fit, ring_arc_twin};

type Made = Result<(Toolpath, Vec<Warning>), GenError>;

/// `run` on `job`, or `run` on it with the ring arcs of `main`.
pub(super) fn settled(job: GenJob, run: impl Fn(GenJob) -> Made) -> Made {
    if !matches!(job.params, OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. }) {
        return run(job);
    }
    if job.chorded {
        return ring_arc_twin::with_main(|| run(job));
    }
    let again = job.clone();
    let (ours, with_lines) = ring_arc_twin::watched(|| run(job));
    let says = match &ours {
        Err(e) => !matches!(e, GenError::Cancelled),
        Ok((path, found)) => !found.iter().all(is_of_notes) || path.notes.iter().any(|n| reads_the_cuts(n)),
    };
    if !(with_lines && says) {
        return ours;
    }
    let main = ring_arc_twin::with_main(|| run(again));
    match (&ours, &main) {
        (Ok(o), Ok(m)) if nothing_new(o, m) => ours,
        _ => main,
    }
}

/// Whether a note comes from a reading of the cuts: the one of carried
/// stock beside the declared one names the first move that reaches it.
fn reads_the_cuts(note: &str) -> bool {
    [CARRIED_OUTSIDE_DECLARED, CARRIED_OUTSIDE_NOTED].iter().any(|n| note.starts_with(n))
}

/// The findings that say again what a note of the planner says, at the
/// first cut. The planner's notes are those of `main` already.
fn is_of_notes(w: &Warning) -> bool {
    use Warning as W;
    matches!(w, W::StrategyFallback { .. } | W::EntryNotRecommended { .. } | W::EntryStandIn { .. } | W::PlungeIntoStock { .. } | W::StandInDive { .. })
}

/// Whether each finding and each note of `ours` is one of `main` too.
fn nothing_new(ours: &(Toolpath, Vec<Warning>), main: &(Toolpath, Vec<Warning>)) -> bool {
    let mut left: Vec<&Warning> = main.1.iter().collect();
    let found = ours.1.iter().all(|w| {
        let at = left.iter().position(|v| same_finding((w, &ours.0), (v, &main.0)));
        at.map(|at| left.swap_remove(at)).is_some()
    });
    let said = notes_but_fit(&main.0);
    found && notes_but_fit(&ours.0).iter().all(|n| said.contains(n))
}

/// Whether two findings say the same about the same move: a line in the
/// place of an arc moves the later moves on in the list.
fn same_finding((w, ours): (&Warning, &Toolpath), (v, main): (&Warning, &Toolpath)) -> bool {
    let moves = |w: &Warning| verify::moves_named(w);
    let same_move = moves(w).into_iter().zip(moves(v)).all(|at| match at {
        (Some(i), Some(k)) => ours.moves.get(i).is_some_and(|m| main.moves.get(k) == Some(m)),
        (i, k) => i == k,
    });
    same_move && said(w).is_some_and(|s| said(v) == Some(s))
}

/// What a finding says without the numbers of its moves.
fn said(w: &Warning) -> Option<serde_json::Value> {
    let mut v = serde_json::to_value(w).ok()?;
    for fields in v.as_object_mut()?.values_mut().filter_map(serde_json::Value::as_object_mut) {
        fields.remove("at");
        fields.remove("moves");
    }
    Some(v)
}

#[cfg(test)]
#[path = "ring_arc_choice_tests.rs"]
mod tests;
