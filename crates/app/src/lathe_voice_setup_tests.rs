//! #9295: a job with a mill and a lathe setup. Whether a cached path with a stated chip-break
//! retract may reach a lathe post is asked of the machine of the operation's OWN setup: not of
//! the machine of the document or of the first setup, and not of the active setup's.
//! Provenance: our own fixtures.

use super::tests::{hole, op_entity};
use super::*;
use crate::cl::{ChipBreak, CycleKind};
use crate::commands::{ActivateSetup, CreateSetup, History, SetSetupMachine};
use crate::machine::Machine;
use crate::operation::OpType;
use crate::schema::Operation;

#[test]
fn a_stated_retract_is_judged_by_the_machine_of_the_operations_own_setup() {
    for lathe_first in [false, true] {
        let world = crate::world::new_world();
        let mut h = History::default();
        for setup in ["Setup1", "Setup2"] {
            h.execute(&world, CreateSetup::new(&world, None, None).expect(setup));
            let kind = if (setup == "Setup1") == lathe_first { "lathe" } else { "mill" };
            let machine = Machine { model: kind.into(), kind: Some(kind.into()), ..Default::default() };
            h.execute(&world, SetSetupMachine::new(&world, setup, Some((format!("{kind}.mch"), Some(machine)))).expect("mount"));
            let mut path = hole(0.0, 0.0);
            (path.cycles[0].kind, path.cycles[0].chip_break) = (CycleKind::Peck, ChipBreak { retract: Some(0.2) });
            let e = op_entity(&world, &format!("in-{kind}"), OpType::Drill, path);
            let op = model::operation_of(&world, &e).expect("op");
            world.entity_from_id(e).set(Operation { setup: Some(setup.into()), ..op });
        }
        for active in ["Setup1", "Setup2"] {
            h.execute(&world, ActivateSetup::new(&world, Some(active)).expect("activate"));
            let door = |op: &str| at_post(&world, [op], "capabilities = 2;", None);
            let at = format!("the lathe is the first setup: {lathe_first}, active {active}");
            assert_eq!(door("in-mill"), Ok(()), "{at}");
            let why = door("in-lathe").expect_err(&at);
            assert!(why.starts_with("in-lathe: a chip-break retract is for the mill's Z holes: the setup's machine is a lathe"), "{at}: {why}");
        }
    }
}
