//! #1447: marking first - a Laser Profile flagged as a marking pass runs,
//! and posts, before a cut that stands ahead of it in the list; the flag
//! is one undo step, its refusals name the op, and it survives a save and
//! reopen at the v104 file step (a file without one keeps its version).
//!
//! Provenance: our own tests over our own fixtures (the shipped Grbl laser
//! template and the holed plate of `laser_profile.rs`).
//!
//! Gate map (#1447): covers app::marking_first, app::setup::operation_order
//! and app::program_entry::sequence (the marking phase),
//! app::commands::operation::marking (SetOperationMarking),
//! app::project::marking_version (MARKING_PROJECT_VERSION).

use flecs_ecs::prelude::*;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetOperationMarking, SetStock,
};
use camcraft_app::operation::{retype_params, LaserOp, OpParams, OpType, SrcRef};
use camcraft_app::schema::Operation;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, posting, program_entry, project, setup};
use camcraft_tools::laser::laser_tool;

use super::laser_profile::{holed_plate, laser_op, HEAD};

const MACHINE: &str = "Grbl laser cutter (template)";

/// The shipped laser cutter with two Laser Profiles over the plate: `Cut`
/// at 80 % power first in the list, then `Mark` at 10 %.
fn cut_then_mark() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, MACHINE).expect("the shipped laser cutter mounts"));
    h.execute(&world, AddTool::new(&world, HEAD, laser_tool(0.2)).expect("laser head"));
    h.execute(&world, ImportModel::from_mesh("plate", holed_plate()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 3.0 }, Location::default()).expect("stock"));
    for (name, power) in [("Cut", 80.0), ("Mark", 10.0)] {
        let op = LaserOp { power, ..laser_op() };
        let src = SrcRef::Entity("plate".into());
        h.execute(&world, CreateOperation::new(&world, name, HEAD, src, OpParams::LaserProfile(op)).expect("op"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generates"));
    }
    (world, h)
}

fn names(ops: Vec<(String, flecs_ecs::prelude::Entity)>) -> Vec<String> {
    ops.into_iter().map(|(n, _)| n).collect()
}

/// The S word of the first beam-on line of the posted program.
fn first_beam(world: &World) -> String {
    let file = std::env::temp_dir().join(format!("camcraft_marking_first_{}.nc", std::process::id()));
    let posted = posting::post_setup(world, &file).expect("the program posts");
    let _ = std::fs::remove_file(&file);
    posted.program.lines().find(|l| l.starts_with("M3 S")).map(str::to_owned).expect("a beam-on line")
}

#[test]
fn a_marking_pass_posts_before_the_cut_that_stands_ahead_of_it() {
    let (world, mut h) = cut_then_mark();
    assert_eq!(names(setup::operation_order(&world)), ["Cut", "Mark"], "list order without the flag");
    assert_eq!(first_beam(&world), "M3 S800", "the cut posts first without the flag");

    h.execute(&world, SetOperationMarking::new(&world, "Mark", true).expect("a laser op can mark"));
    assert_eq!(names(setup::operation_order(&world)), ["Mark", "Cut"], "the marking pass runs first");
    // A move in the program is a reorder: the moved op's stamp reads the
    // ops ahead of it, so the post refuses it by name until it regenerates.
    let why = posting::program_ops(&world).expect_err("stale after the move");
    assert!(why.contains("Mark") && why.contains("regenerate"), "{why}");
    assert!(h.undo(&world), "one step to undo");
    assert_eq!(names(setup::operation_order(&world)), ["Cut", "Mark"], "one undo restores the order");
    assert!(h.redo(&world), "one step to redo");
    for name in ["Mark", "Cut"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("regenerates"));
    }
    assert_eq!(names(posting::program_ops(&world).expect("the program")), ["Mark", "Cut"]);
    assert_eq!(names(program_entry::sequence(&world)), ["Mark", "Cut"], "the list walk agrees");
    assert_eq!(first_beam(&world), "M3 S100", "the mark posts before the cut");
}

#[test]
fn the_flag_is_refused_by_name_and_survives_a_save_at_v104() {
    let (world, mut h) = cut_then_mark();
    let plain: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("saves")).expect("json");
    assert!(plain["version"].as_u64().is_some_and(|v| v < u64::from(project::MARKING_PROJECT_VERSION)), "{}", plain["version"]);
    assert!(!plain.to_string().contains("\"marking\""), "no flag, no key");

    let why = SetOperationMarking::new(&world, "Cut", false).err().expect("not a marking pass").to_string();
    assert!(why.contains("'Cut' is not a marking pass"), "{why}");
    h.execute(&world, SetOperationMarking::new(&world, "Mark", true).expect("marks"));
    let why = SetOperationMarking::new(&world, "Mark", true).err().expect("already marking").to_string();
    assert!(why.contains("'Mark' is already a marking pass"), "{why}");

    let text = project::save_text(&world).expect("saves");
    let saved: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(saved["version"].as_u64(), Some(u64::from(project::MARKING_PROJECT_VERSION)));
    let again = camcraft_app::world::new_world();
    project::open(&again, &text).expect("a v104 file opens");
    assert_eq!(names(setup::operation_order(&again)), ["Mark", "Cut"], "the flag survives the reopen");
}

/// `Mark` turned into a Pocket in place, the way a kind change leaves the
/// flag behind: the op keeps its meta, so a flagged op stands on a milling
/// kind. (The kind change command refuses a mill on a laser machine, so the
/// test sets the component itself.)
fn turn_into_pocket(world: &World, name: &str) {
    let entity = model::find_by_name(world, name).expect("the op");
    let op = model::operation_of(world, &entity).expect("an operation");
    let params = retype_params(&op.params, OpType::Pocket.ordinal());
    entity.entity_view(world).set(Operation { params, stamp: None, ..op });
}

#[test]
fn a_stale_flag_on_a_milling_op_is_not_saved() {
    // #1447: the flag acts on a jet op only, and only there is it saved. A
    // flag left on an op whose kind became a mill writes no key and no v104,
    // so the file stays one this build can reopen.
    let (world, mut h) = cut_then_mark();
    h.execute(&world, SetOperationMarking::new(&world, "Mark", true).expect("marks"));
    turn_into_pocket(&world, "Mark");
    let text = project::save_text(&world).expect("saves");
    let saved: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert!(!text.contains("\"marking\""), "a milling op writes no flag");
    assert!(saved["version"].as_u64().is_some_and(|v| v < u64::from(project::MARKING_PROJECT_VERSION)), "{}", saved["version"]);
    project::open(&camcraft_app::world::new_world(), &text).expect("the file reopens");
}

#[test]
fn a_file_that_flags_a_milling_op_is_refused_as_corrupt_on_load() {
    // #1447: this build never writes the flag on a mill, so a hand-edited or
    // foreign v104 file that does is refused by the op's name.
    let (world, _h) = cut_then_mark();
    turn_into_pocket(&world, "Mark");
    let mut saved: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("saves")).expect("json");
    saved["version"] = serde_json::json!(project::MARKING_PROJECT_VERSION);
    let entities = saved["entities"].as_array_mut().expect("entities");
    let op = entities.iter_mut().find(|e| e["name"] == "Mark").expect("the op entity");
    op["operation"]["marking"] = serde_json::json!(true);
    let why = project::open(&camcraft_app::world::new_world(), &saved.to_string()).expect_err("a flagged mill is corrupt").to_string();
    assert!(why.contains("'Mark' states a marking pass"), "{why}");
}
