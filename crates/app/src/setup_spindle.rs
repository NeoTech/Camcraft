//! The work spindle a setup runs on (#4599 part b1).
//!
//! A setup names one of its machine's work spindles by id (`SetupDef::spindle`); a setup that
//! names none runs on the machine's first work spindle. The command refuses an id the setup's
//! machine does not state, and the program gate refuses it again after a machine change.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md 4.2), over the work spindles
//! of `camcraft_post::machine` (#4599 part a).

use std::borrow::Cow;

use flecs_ecs::prelude::{Entity, World};

use crate::machine::{Kind, Machine};
use crate::operation::{Family, OpParams};
use crate::post::Css;
use crate::schema::Operation;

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

/// `machine` with the speed range and the power of the work spindle that `setup` runs on, where
/// that spindle states a tighter one (#4599): the machine's own numbers are those of its main
/// spindle, and a sub-spindle is often slower and weaker. The model then names the spindle, so a
/// finding says whose limit it is. The machine itself where no limit is tighter.
#[must_use]
pub fn narrowed<'a>(world: &World, setup: Option<&str>, machine: &'a Machine) -> Cow<'a, Machine> {
    let stated = of(world, setup);
    let spindle = match stated.as_deref() {
        Some(id) => machine.work_spindles.iter().find(|w| w.id == id),
        None => machine.work_spindles.first(),
    };
    let Some(w) = spindle else { return Cow::Borrowed(machine) };
    let low = |own: Option<f64>, all: Option<f64>| own.filter(|v| all.is_none_or(|a| *v < a));
    let (max, power) = (low(w.max_speed, machine.spindle_max), low(w.power, machine.spindle_power));
    let min = w.min_speed.filter(|v| machine.spindle_min.is_none_or(|a| *v > a));
    if max.is_none() && min.is_none() && power.is_none() {
        return Cow::Borrowed(machine);
    }
    Cow::Owned(Machine {
        model: format!("work spindle '{}' of {}", w.id, machine.model),
        spindle_max: max.or(machine.spindle_max),
        spindle_min: min.or(machine.spindle_min),
        spindle_power: power.or(machine.spindle_power),
        ..machine.clone()
    })
}

/// The constant surface speed `css` with the maximum of the work spindle that `setup` runs on
/// folded into its rpm ceiling, where that is under the machine's own: each lathe post clamps G96
/// to that ceiling, and only one of them reads the work spindles itself.
#[must_use]
pub fn css_of(world: &World, setup: Option<&str>, css: Option<Css>) -> Option<Css> {
    let mut c = css?;
    let machine = crate::machine::of_setup(world, setup).1;
    let own = machine.and_then(|m| narrowed(world, setup, &m).spindle_max.filter(|v| m.spindle_max.is_none_or(|a| *v < a)));
    if let Some(own) = own {
        c.max_rpm = Some(c.max_rpm.map_or(own, |t| t.min(own)));
    }
    Some(c)
}

/// [`narrowed`] for the operation `op` alone: a milling cutter on a mill-turn and a driven tool
/// turn in a spindle of their own, so the work spindle's limits do not hold them. The work turns
/// in a turning operation, and in a Drill along the axis of a lathe. A transfer reads the limits
/// of its two spindles itself (`operation::transfer`).
#[must_use]
pub fn narrowed_for<'a>(world: &World, op: &Operation, machine: &'a Machine) -> Cow<'a, Machine> {
    let setup = op.setup.as_deref();
    let turns_the_work = match &op.params {
        OpParams::Transfer(_) => false,
        OpParams::Drill { cross, .. } => cross.is_empty() && crate::machine::kind_of_setup(world, setup) == Kind::Lathe,
        p => p.kind().info().family() == Family::Turn,
    };
    if turns_the_work { narrowed(world, setup, machine) } else { Cow::Borrowed(machine) }
}

/// [`narrowed`] for the generated operation `e`, by what its path does
/// ([`crate::lathe_voice::on_work_spindle`]): a hole on the axis counts on a mill-turn too, as for
/// the workholding limit (#1174).
#[must_use]
pub fn narrowed_at<'a>(world: &World, e: &Entity, op: &Operation, machine: &'a Machine) -> Cow<'a, Machine> {
    let turns_the_work = !matches!(op.params, OpParams::Transfer(_)) && crate::lathe_voice::on_work_spindle(world, e);
    if turns_the_work { narrowed(world, op.setup.as_deref(), machine) } else { Cow::Borrowed(machine) }
}

/// Each speed limit of `own` (the [`narrowed`] machine) that `rpm` is outside of and that the
/// limits of `machine` itself allow, in words. A speed of 0 is a tool that does not turn.
#[must_use]
pub fn outside(own: &Machine, machine: &Machine, rpm: f64) -> Vec<String> {
    if rpm.is_nan() || rpm <= 0.0 {
        return Vec::new();
    }
    let above = own.spindle_max.filter(|v| rpm > *v && machine.spindle_max.is_none_or(|m| rpm <= m));
    let below = own.spindle_min.filter(|v| rpm < *v && machine.spindle_min.is_none_or(|m| rpm >= m));
    let above = above.map(|v| format!("{rpm:.0} rpm, above the maximum {v:.0} rpm of {}", own.model));
    let below = below.map(|v| format!("{rpm:.0} rpm, below the minimum {v:.0} rpm of {}", own.model));
    above.into_iter().chain(below).collect()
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
