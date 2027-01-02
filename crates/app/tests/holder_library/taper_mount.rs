//! #9803: a tool's library holder taper is checked against the machine's
//! stated `tooling.spindle_mount` in `machine::check_document`.
//! Provenance: issue #9803.

use super::{face_world, regenerate, TOOL};
use camcraft_app::commands::{LoadMachine, SetToolBody};
use camcraft_app::machine::{self, Machine};

fn mill_with_mount(model: &str, spindle_mount: Option<&str>) -> Machine {
    Machine {
        model: model.to_owned(),
        spindle_mount: spindle_mount.map(str::to_owned),
        ..Machine::default()
    }
}

#[test]
fn bt40_holder_on_bt30_machine_names_tool_taper_and_mount() {
    let (world, mut history) = face_world();
    history.execute(&world, SetToolBody::library(&world, TOOL, "BT40 ER32", None, None).expect("pick"));
    regenerate(&world, &mut history);
    let m = mill_with_mount("Test BT30", Some("BT30"));
    let check = machine::check_document(&world, &m).expect("check");
    assert!(
        check
            .problems
            .iter()
            .any(|p| p.contains(TOOL) && p.contains("BT40") && p.contains("BT30")),
        "expected mismatch naming {TOOL}, BT40 and BT30, got: {:?}",
        check.problems
    );
}

#[test]
fn matching_bt30_holder_on_bt30_machine_says_nothing() {
    let (world, mut history) = face_world();
    history.execute(&world, SetToolBody::library(&world, TOOL, "BT30 ER20", None, None).expect("pick"));
    regenerate(&world, &mut history);
    let m = mill_with_mount("Test BT30", Some("BT30"));
    let check = machine::check_document(&world, &m).expect("check");
    assert!(check.problems.is_empty(), "expected no problems, got: {:?}", check.problems);
}

#[test]
fn unstated_machine_mount_says_nothing_for_bt40_holder() {
    let (world, mut history) = face_world();
    history.execute(&world, SetToolBody::library(&world, TOOL, "BT40 ER32", None, None).expect("pick"));
    regenerate(&world, &mut history);
    let m = mill_with_mount("Unstated Mount", None);
    let check = machine::check_document(&world, &m).expect("check");
    assert!(check.problems.is_empty(), "expected no problems, got: {:?}", check.problems);
}

#[test]
fn standalone_er_chuck_on_bt30_machine_says_nothing() {
    let (world, mut history) = face_world();
    history.execute(&world, SetToolBody::library(&world, TOOL, "ER32 chuck", None, None).expect("pick"));
    regenerate(&world, &mut history);
    let m = mill_with_mount("Test BT30", Some("BT30"));
    let check = machine::check_document(&world, &m).expect("check");
    assert!(check.problems.is_empty(), "expected no problems, got: {:?}", check.problems);
}

#[test]
fn changing_machine_from_bt40_to_bt30_flags_existing_bt40_holder() {
    let (world, mut history) = face_world();
    history.execute(&world, SetToolBody::library(&world, TOOL, "BT40 ER32", None, None).expect("pick"));
    regenerate(&world, &mut history);
    let bt40 = mill_with_mount("Test BT40", Some("BT40"));
    let bt30 = mill_with_mount("Test BT30", Some("BT30"));

    history.execute(&world, LoadMachine::new(&world, "bt40.mch".into(), Some(bt40)).expect("load bt40"));
    let (_, m1) = machine::of(&world);
    let ok = machine::check_document(&world, m1.as_ref().expect("bt40")).expect("check bt40");
    assert!(ok.problems.is_empty(), "expected clean on BT40, got: {:?}", ok.problems);

    history.execute(&world, LoadMachine::new(&world, "bt30.mch".into(), Some(bt30)).expect("load bt30"));
    let (_, m2) = machine::of(&world);
    let bad = machine::check_document(&world, m2.as_ref().expect("bt30")).expect("check bt30");
    assert!(
        bad.problems
            .iter()
            .any(|p| p.contains(TOOL) && p.contains("BT40") && p.contains("BT30")),
        "expected mismatch after machine change, got: {:?}",
        bad.problems
    );
}
