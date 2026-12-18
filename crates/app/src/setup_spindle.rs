//! The work spindle a setup runs on (#4599 part b1).
//!
//! A setup names one of its machine's work spindles by id (`SetupDef::spindle`); a setup that
//! names none runs on the machine's first work spindle. The command refuses an id the setup's
//! machine does not state, and the program gate refuses it again after a machine change.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md 4.2), over the work spindles
//! of `camcraft_post::machine` (#4599 part a).

use flecs_ecs::prelude::World;

use crate::machine::Machine;

/// Why `id` cannot be a work-spindle id, or `None` when it can (the machine file's own rule:
/// 1-32 letters, digits, '_' or '-').
#[must_use]
pub fn invalid_id(id: &str) -> Option<String> {
    let ok = !id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    (!ok).then(|| format!("{id:?} is not a work spindle id (1-32 letters, digits, '_' or '-')"))
}

/// The spindle a setup states, if any.
#[must_use]
pub fn of(world: &World, setup: Option<&str>) -> Option<String> {
    let name = crate::setup::effective(world, setup)?;
    crate::setup::def_of(world, &name)?.spindle
}

/// Why `machine` cannot run a setup on work spindle `id`, or `None`.
#[must_use]
pub fn missing(machine: &Machine, id: &str) -> Option<String> {
    if machine.work_spindles.iter().any(|w| w.id == id) {
        return None;
    }
    let ids: Vec<&str> = machine.work_spindles.iter().map(|w| w.id.as_str()).collect();
    let states = if ids.is_empty() { "no work spindle".to_owned() } else { format!("work spindles {}", ids.join(", ")) };
    Some(format!("the machine '{}' states no work spindle '{id}' (it states {states})", machine.model))
}

/// The gate's refusals for one setup on `machine`.
#[must_use]
pub fn problems(world: &World, setup: &str, machine: &Machine) -> Vec<String> {
    of(world, Some(setup))
        .and_then(|id| missing(machine, &id))
        .map(|why| vec![format!("setup '{setup}' runs on a spindle its machine lacks: {why}")])
        .unwrap_or_default()
}
