//! The machine-family command gate (split from `commands/operation/gates.rs`, **400-line files**).
//! Provenance: our own domain model; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::commands::CommandError;
use crate::operation::OpParams;

/// The family gate (M5.2 stage A): which machine a kind lives on is
/// registry data - the row's [`Family`] read against the kind of the
/// machine the op's setup mounts (#388) - so the door opens on the table in `kinds.rs`, not
/// on a hand-typed list that forgets the twenty-second kind. A
/// mill-turn admits both families; an unstated machine is a mill
/// (the kind_of law the whole app already reads the document by).
/// The ribbon's darkening is a courtesy; this door is the law - an
/// op whose family the steel cannot spin never enters the document,
/// and the refusal names both sides by name.
pub(super) fn family_gate(world: &World, context: Option<&str>, params: &OpParams) -> Result<(), CommandError> {
    use crate::operation::Family;
    // #3406: a part-in-spindle setup on a mill has its own door.
    if let Some(verdict) = crate::part_in_spindle::door(world, context, params) {
        return verdict.map_err(CommandError::Invalid);
    }
    let info = params.kind().info();
    let family = info.family();
    // #388: the machine of the setup the op lives in - the active one
    // for a new op, the op's own for a paste or a retype.
    let machine = crate::machine::kind_of_setup(world, context);
    // The per-kind word (M13.5 A): the family table, plus the Drill
    // kind's admission on a plain lathe for the axial hole.
    if info.admits(machine) {
        return Ok(());
    }
    // #669: a plasma table cuts only the plasma family (#670); the
    // refusal names the table's rule, not a mill to mount.
    if machine == crate::machine::Kind::Plasma {
        return Err(CommandError::Invalid(format!(
            "a {} operation is {} work; the setup's machine is a plasma table, which cuts only plasma operations (a Plasma Profile)",
            params.kind(),
            family.work(),
        )));
    }
    // #4081: a laser cutter cuts only laser work (a Laser Profile).
    if machine == crate::machine::Kind::Laser {
        return Err(CommandError::Invalid(format!(
            "a {} operation is {} work; the setup's machine is a laser cutter, which cuts only laser operations (a Laser Profile)",
            params.kind(),
            family.work(),
        )));
    }
    // #532: wire EDM work needs a wire EDM, and a wire EDM cuts only it.
    if family == Family::WireEdm || machine == crate::machine::Kind::WireEdm {
        return Err(CommandError::Invalid(format!(
            "a {} operation is {} work; the setup's machine is a {} - {}",
            params.kind(),
            family.work(),
            machine.label(),
            if family == Family::WireEdm { "mount a wire EDM first" } else { "a wire EDM cuts only wire EDM operations (a Wire Contour)" },
        )));
    }
    // #7712: no machine runs a custom op yet, so no mount helps.
    if family == Family::Custom {
        return Err(CommandError::Invalid(format!("this build stores a {} but cannot create or edit it yet", params.kind())));
    }
    // #1291: an unmounted setup reads as a mill (the kind_of law), so
    // the words must not call it one - they say no machine is mounted.
    let mounted = crate::machine::of_setup(world, context).1.is_some();
    let clause = if mounted {
        format!("the setup's machine is a {}", machine.word())
    } else {
        "the setup has no machine mounted".to_owned()
    };
    // #670: plasma work needs a plasma table - no mill or lathe (nor a
    // mill-turn) strikes an arc.
    if family == Family::Plasma {
        return Err(CommandError::Invalid(format!(
            "a {} operation is plasma cutting work; {clause} - mount a plasma table first",
            params.kind(),
        )));
    }
    // #1883: waterjet work needs a waterjet - no mill-turn carries a jet.
    if family == Family::Waterjet {
        return Err(CommandError::Invalid(format!(
            "a {} operation is waterjet work; {clause} - mount a waterjet first",
            params.kind(),
        )));
    }
    // #4081: laser work needs a laser cutter - no mill-turn carries a
    // beam.
    if family == Family::Laser {
        return Err(CommandError::Invalid(format!(
            "a {} operation is laser cutting work; {clause} - mount a laser cutter first",
            params.kind(),
        )));
    }
    // #541: sinker work needs a sinker EDM - nothing else feeds an
    // electrode.
    if family == Family::Sinker {
        return Err(CommandError::Invalid(format!(
            "a {} operation is sinker EDM work; the setup's machine is a {} - mount a sinker EDM first",
            params.kind(),
            machine.word(),
        )));
    }
    Err(CommandError::Invalid(format!(
        "a {} operation is {} work; {clause} - mount a {} (or a mill-turn) first",
        params.kind(),
        family.work(),
        family.machine(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::Kind;
    use crate::operation::{OpType, seed_params};

    /// #7712: the stored-only kind is on no machine, and its refusal does
    /// not tell the user to mount one.
    #[test]
    fn a_custom_op_is_on_no_machine_and_its_door_says_so() {
        let params = seed_params(OpType::Custom.ordinal());
        assert!(params.is_sane(), "the seed is an empty graph");
        for kind in [Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma, Kind::Waterjet, Kind::Laser, Kind::WireEdm, Kind::SinkerEdm] {
            assert!(!params.kind().info().admits(kind), "{}", kind.word());
        }
        let refused = family_gate(&crate::world::new_world(), None, &params);
        let Err(CommandError::Invalid(why)) = refused else { panic!("the door stays shut: {refused:?}") };
        assert_eq!(why, "this build stores a Custom Op but cannot create or edit it yet");
    }
}
