//! #10170: a kerf that is no number or a spark gap that nobody states says nothing about the space of the tools, so each fixture
//! is near. The post refuses such a path as an old one before it reads the question, so this reads
//! [`Reach::of`] itself.
//! Provenance: our own job over the synthetic sinker machine of the sinker suites.

use super::*;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, LoadMachine, SetStock};
use crate::operation::{Height, OpType, SinkerDatum, SrcRef, seed_params};
use crate::posting::sections::sections;
use crate::stock::StockShape;

/// A burn of 10 mm in a block of 40 x 40 x 20 mm.
fn burn(world: &World) -> Section {
    let mut h = History::default();
    let machine = machine::parse_mch(include_str!("../tests/edm/sinker-iso-dialect.mch")).expect("the machine");
    h.execute(world, LoadMachine::new(world, "sinker.mch".into(), Some(machine)).expect("load"));
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Default::default()).expect("the stock"));
    h.execute(world, AddTool::new(world, "Rib", camcraft_tools::electrode::electrode_tool(10.0, 6.0, 30.0, 15.0)).expect("the electrode"));
    let mut params = seed_params(OpType::SinkerBurn as usize);
    let OpParams::SinkerBurn(op) = &mut params else { panic!("expected a burn") };
    (op.clearance_z, op.top_z, op.floor_z) = (Height::fixed(25.0), Height::fixed(20.0), Height::fixed(10.0));
    (op.datum, op.depth, op.feed, op.condition) = (SinkerDatum::WorkTop, 10.0, 40.0, "S1".into());
    h.execute(world, CreateOperation::new(world, "Burn", "Rib", SrcRef::Stock, params).expect("the burn"));
    h.execute(world, GenerateOperation::new(world, "Burn").expect("its path"));
    let ops = posting::program_ops(world).expect("the program");
    sections(world, &ops, true).pop().expect("its section")
}

fn known(world: &World, section: &Section) -> bool {
    Reach::of(world, Some(&[]), &[section], &[]).is_some()
}

#[test]
fn a_spark_gap_that_nobody_can_read_makes_each_fixture_near() {
    let world = crate::world::new_world();
    let mut section = burn(&world);
    assert!(known(&world, &section), "a gap of 0.05 mm");
    let (path, mounted) = machine::of_setup(&world, None);
    // `LoadMachine` refuses a gap that is no number.
    let mut machine = mounted.clone().expect("the machine");
    machine.edm.as_mut().expect("its conditions").conditions[0].gap = None;
    History::default().execute(&world, LoadMachine::new(&world, path.clone(), Some(machine)).expect("load"));
    assert!(!known(&world, &section), "a condition with no gap");
    History::default().execute(&world, LoadMachine::new(&world, path, mounted).expect("load"));
    assert!(known(&world, &section), "the machine as before");
    let OpParams::SinkerBurn(op) = &mut section.op.params else { panic!("expected a burn") };
    op.condition = "another one".into();
    assert!(!known(&world, &section), "a condition that the machine does not have");
}

/// The path and the head of the burn, with the numbers of a sheet cut.
#[test]
fn a_kerf_that_is_no_number_makes_each_fixture_near() {
    let world = crate::world::new_world();
    let mut section = burn(&world);
    for (kerf, reads) in [(None, true), (Some(2.0), true), (Some(f64::NAN), false), (Some(f64::INFINITY), false)] {
        for kind in [OpType::LaserProfile, OpType::PlasmaProfile, OpType::WaterjetProfile] {
            section.op.params = seed_params(kind as usize);
            match &mut section.op.params {
                OpParams::LaserProfile(p) => p.kerf = kerf,
                OpParams::PlasmaProfile(p) => p.kerf = kerf,
                OpParams::WaterjetProfile(p) => p.kerf = kerf,
                other => panic!("no sheet cut: {other:?}"),
            }
            assert_eq!(known(&world, &section), reads, "{kind:?}, {kerf:?}");
        }
    }
}
