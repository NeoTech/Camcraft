//! What the post and its gate read of the findings of `seat_check`.
//! Provenance: our own code, moved here from `seat_check` (#10176) for the size of that file.

use flecs_ecs::prelude::World;

use super::{Finding, Level, findings};
use crate::setup;
use crate::posting::{GateProblemKind, GateReport, GateWarning};

/// Does `f` hold the post: a hold, in a setup that posts?
#[must_use]
pub fn holds(world: &World, f: &Finding) -> bool {
    f.level == Level::Hold && first_op(world, f).is_some()
}

/// The first operation of the program that cuts in the setup of `f`.
fn first_op(world: &World, f: &Finding) -> Option<String> {
    // No declared setup is the empty name.
    let here = |e: &flecs_ecs::prelude::Entity| crate::program_entry::effective_setup(world, e).unwrap_or_default() == f.setup;
    crate::active_program::active(world).into_iter().find(|(_, e)| here(e)).map(|(n, _)| n)
}

/// What a written program of `setups` says besides: each seat that was not
/// judged.
pub(crate) fn said(world: &World, setups: &[String]) -> Vec<String> {
    // An operation that names no setup is in the first one.
    let first = setup::first(world).unwrap_or_default();
    let here = |f: &Finding| setups.iter().any(|s| *s == f.setup || (s.is_empty() && f.setup == first));
    let mine = |f: &Finding| f.level == Level::Unchecked && here(f) && first_op(world, f).is_some();
    findings(world).iter().filter(|f| mine(f)).map(Finding::text).collect()
}

/// The post gate's clause. A warning goes on the first operation of the setup.
pub(crate) fn judge(world: &World, gate: &mut GateReport) {
    for f in findings(world) {
        let Some(op) = first_op(world, &f) else { continue };
        match f.level {
            Level::Hold => gate.add(GateProblemKind::CarriedFixture, [f.text()]),
            Level::Unchecked => gate.warnings.push(GateWarning { op, kind: f.kind, message: f.text() }),
            Level::Note => {}
        }
    }
}
