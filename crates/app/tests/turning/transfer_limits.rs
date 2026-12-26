//! #7357 (pre-read of head cf845ffc): the limits of the machine around a transfer. The slides are
//! judged on the corner of the blade that the post writes; an operation on the sub-spindle is
//! judged by that spindle's own speeds; and the `unload` law reads the end of the setup that a new
//! operation goes to.
//!
//! Expected values come from the inputs: the near edge of the blade cuts the parting plane at
//! Main z -10 and the blade is 3 mm wide. Its centre stands at -11.5, its +Z corner (orientation
//! 1) at -10 and its -Z corner (orientation 2) at -13.
//!
//! Provenance: our own tests; the fixture is that of `transfer_carry.rs`.
//!
//! Gate map (#4599): covers camcraft_app::machine (lathe_stroke, the spindle check),
//! camcraft_app::setup_spindle (narrowed), camcraft_app::operation::transfer (sync speed, unload).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::ChangeTool;
use camcraft_app::machine::AxisLimits;
use camcraft_app::tools::{catalog, Tool};

use super::transfer_piece::four_setups;
use super::*;

/// Give the catalog tool `name` of the document a change.
fn retool(world: &World, h: &mut History, name: &str, change: impl FnOnce(Tool) -> Tool) {
    let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog entry");
    h.execute(world, ChangeTool::new(world, name, change(tool)).expect("the tool"));
}

/// The problems of the machine check that start with `op`.
fn said_of(world: &World, machine: &Machine, op: &str) -> Vec<String> {
    let all = camcraft_app::machine::check_document(world, machine).expect("checks").problems;
    all.into_iter().filter(|p| p.starts_with(op)).collect()
}

#[test]
fn the_part_off_of_a_transfer_is_judged_on_the_posted_corner_of_the_blade() {
    // (orientation, the floor of the Z band, whether T1 leaves it)
    for (orientation, floor, leaves) in [(2, -12.5, true), (2, -13.5, false), (1, -10.5, false), (1, -9.5, true)] {
        let mut machine = sub_lathe();
        machine.axes.insert(0, AxisLimits { name: "Z".to_owned(), travel: Some((floor, 100.0)), ..AxisLimits::default() });
        let (world, mut h) = carry_world(true, machine.clone());
        retool(&world, &mut h, BLADE, |t| Tool { orientation: Some(orientation), ..t });
        hand_over(&world, &mut h, transfer());
        let path = model::toolpath_of(&world, &model::find_by_name(&world, "T1").expect("T1")).expect("a path").path;
        let low = path.moves.iter().map(|m| m.to.z).fold(f64::MAX, f64::min);
        assert!((low + 11.5).abs() < 1e-6, "the blade centre stands at {low}");
        let said = said_of(&world, &machine, "T1");
        assert_eq!(said.iter().any(|p| p.contains("in Z, the stroke is")), leaves, "{orientation}, {floor}: {said:?}");
    }
}

/// The sub lathe with `main` stated for the machine, and own numbers for the sub-spindle.
fn slow_sub(max: Option<f64>, min: Option<f64>, power: Option<f64>) -> Machine {
    let mut m = Machine { spindle_max: Some(5000.0), spindle_power: Some(15.0), ..sub_lathe() };
    let sub = m.work_spindles.iter_mut().find(|w| w.id == "sub").expect("the sub-spindle");
    (sub.max_speed, sub.min_speed, sub.power) = (max, min, power);
    m
}

#[test]
fn an_operation_on_the_sub_spindle_is_held_to_the_speed_of_that_spindle() {
    for (rpm, over) in [(2500.0, true), (1500.0, false)] {
        let machine = slow_sub(Some(1500.0), None, None);
        let (world, mut h) = carry_world(true, machine.clone());
        retool(&world, &mut h, INSERT, |t| Tool { rpm, turning: None, ..t });
        hand_over(&world, &mut h, transfer());
        face_in_sub(&world, &mut h).expect("F1 generates in Sub");
        let all = camcraft_app::machine::check_document(&world, &machine).expect("checks").problems;
        let named = all.iter().any(|p| p.contains("above the maximum 1500 rpm of work spindle 'sub'"));
        assert_eq!(named, over, "{rpm}: {all:?}");
        let gate = camcraft_app::posting::verification_gate(&world);
        assert_eq!(gate.iter().any(|p| p.contains("work spindle 'sub'")), over, "{rpm}: {gate:?}");
    }
}

#[test]
fn only_a_tighter_limit_of_the_work_spindle_counts() {
    let read = |setup: &str, machine: &Machine| {
        let (world, _h) = carry_world(true, machine.clone());
        let own = camcraft_app::setup_spindle::narrowed(&world, Some(setup), machine).into_owned();
        (own.spindle_max, own.spindle_min, own.spindle_power)
    };
    let machine = slow_sub(Some(1500.0), Some(100.0), Some(5.0));
    // One finding for one limit: what is over the limit of the machine is its own finding.
    let own = Machine { spindle_max: Some(1500.0), spindle_min: Some(100.0), ..machine.clone() };
    let count = |rpm: f64| camcraft_app::setup_spindle::outside(&own, &machine, rpm).len();
    assert_eq!([0.0, 50.0, 100.0, 1500.0, 1501.0, 5000.0, 5001.0].map(count), [0, 1, 0, 0, 1, 1, 0]);
    assert_eq!(read("Sub", &machine), (Some(1500.0), Some(100.0), Some(5.0)));
    assert_eq!(read("Main", &machine), (Some(5000.0), None, Some(15.0)));
    // A spindle that states more than its machine does not lift the limit of the machine.
    assert_eq!(read("Sub", &slow_sub(Some(6000.0), None, Some(20.0))), (Some(5000.0), None, Some(15.0)));
}

#[test]
fn a_sync_speed_under_the_floor_of_a_work_spindle_is_refused_by_name() {
    let machine = slow_sub(Some(4000.0), Some(1000.0), None);
    let (world, _h) = carry_world(true, machine);
    let t = OpParams::Transfer(transfer());
    let door = CreateOperation::new(&world, "T1", BLADE, SrcRef::Entity("part".into()), t);
    let said = door.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains("sync speed 800 rpm is below the 1000 rpm that work spindle 'sub' states"), "{said}");
}

#[test]
fn an_unload_transfer_ahead_of_an_operation_in_a_later_setup_is_refused_at_the_door() {
    let (world, mut h) = carry_world(true, sub_lathe());
    h.execute(&world, ActivateSetup::new(&world, Some("Sub")).expect("activate Sub"));
    h.execute(&world, CreateOperation::new(&world, "F1", INSERT, SrcRef::Entity("part".into()), facing()).expect("F1"));
    h.execute(&world, ActivateSetup::new(&world, Some("Main")).expect("activate Main"));
    let t = OpParams::Transfer(TransferOp { unload: true, ..transfer() });
    let door = CreateOperation::new(&world, "T1", BLADE, SrcRef::Entity("part".into()), t);
    let said = door.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains("the transfer states unload") && said.contains("'F1' behind it"), "{said}");
}

#[test]
fn an_unload_transfer_does_not_refuse_a_new_operation_in_a_setup_ahead_of_it() {
    let machine = crate::turning_transfer_post::worded_lathe_with(camcraft_post::machine::ZSense::Post);
    let (world, mut h) = four_setups(&machine);
    let t = OpParams::Transfer(TransferOp { to_setup: "Back".to_owned(), part_off: None, unload: true, ..transfer() });
    h.execute(&world, CreateOperation::new(&world, "T2", BLADE, SrcRef::Entity("part".into()), t).expect("T2 in Third"));
    let make = |setup: &str, h: &mut History| {
        h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
        CreateOperation::new(&world, "F2", INSERT, SrcRef::Entity("part".into()), facing()).err().map(|e| e.to_string())
    };
    assert_eq!(make("Main", &mut h), None);
    for behind in ["Third", "Back"] {
        let said = make(behind, &mut h).unwrap_or_default();
        assert!(said.contains("the transfer 'T2' states unload"), "{behind}: {said}");
    }
}

#[test]
fn the_rest_of_stage_two_starts_from_the_hand_over() {
    // #9143 lets the chain of the rest go past a setup that cuts nothing. A transfer is a step of
    // the program, so the chain of F1 ends at the hand-over and reads its piece.
    let read = |t: TransferOp| {
        let (world, mut h) = carry_world(true, sub_lathe());
        hand_over(&world, &mut h, t);
        face_in_sub(&world, &mut h).expect("F1 generates in Sub");
        camcraft_app::rest::carried_digest(&world, "F1", Some("Sub"))
    };
    let piece = read(transfer());
    assert!(piece.is_some(), "the chain of F1 has no hand-over");
    assert_eq!(piece, read(transfer()), "one document has one digest");
    // The piece is 1 mm longer when the parting plane is 1 mm lower.
    let longer = PartOffCut { bottom_z: Height::fixed(PLANE - 1.0), ..cut() };
    assert_ne!(piece, read(TransferOp { part_off: Some(longer), ..transfer() }));
}

/// A mill-turn or a lathe whose first work spindle states 1500 rpm and the machine 5000.
fn slow_main(kind: &str) -> Machine {
    let mut m = Machine { kind: Some(kind.to_owned()), ..slow_sub(None, None, None) };
    m.work_spindles.iter_mut().for_each(|w| w.max_speed = Some(1500.0));
    m
}

#[test]
fn only_an_operation_that_turns_the_work_is_held_to_the_work_spindle() {
    // On a mill-turn the milling cutter turns in its own head: 3000 rpm is no speed of the work.
    let machine = slow_main("mill-turn");
    let (world, mut h) = carry_world(true, machine.clone());
    for tool in [MILL, INSERT] {
        retool(&world, &mut h, tool, |t| Tool { rpm: 3000.0, turning: None, ..t });
    }
    let contour = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Contour.ordinal());
    for (name, tool, params) in [("M1", MILL, contour), ("F1", INSERT, facing())] {
        h.execute(&world, CreateOperation::new(&world, name, tool, SrcRef::Entity("part".into()), params).expect(name));
        h.execute(&world, GenerateOperation::new(&world, name).expect(name));
    }
    let named = |op: &str| said_of(&world, &machine, op).iter().any(|p| p.contains("maximum 1500 rpm of work spindle"));
    assert!(!named("M1"), "{:?}", said_of(&world, &machine, "M1"));
    assert!(named("F1"), "{:?}", said_of(&world, &machine, "F1"));
}

#[test]
fn the_suggested_speed_of_a_drill_reads_the_spindle_that_turns() {
    // A lathe drills with the work turning; a mill-turn can drill with its own head.
    for (kind, limit) in [("lathe", Some(1500.0)), ("mill-turn", Some(5000.0))] {
        let machine = slow_main(kind);
        let (world, mut h) = carry_world(true, machine.clone());
        h.execute(&world, CreateOperation::new(&world, "F1", INSERT, SrcRef::Entity("part".into()), facing()).expect("F1"));
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "F1").expect("F1")).expect("an operation");
        op.params = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Drill.ordinal());
        assert_eq!(camcraft_app::setup_spindle::narrowed_for(&world, &op, &machine).spindle_max, limit, "{kind}");
    }
}
