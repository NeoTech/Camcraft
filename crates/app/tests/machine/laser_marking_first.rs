//! #1447: marking first - a Laser Profile flagged as a marking pass runs,
//! and posts, before a cut that stands ahead of it in the list; the flag
//! is one undo step, its refusals name the op, and it survives a save and
//! reopen at the v105 file step (a file without one keeps its version),
//! also beside #7882's v104 tab positions.
//! Commands that pin positions count them without the phase, a move across
//! the marking line is refused by name, and a refused load keeps the world.
//!
//! Provenance: our own tests over our own fixtures (the shipped Grbl laser
//! template and the holed plate of `laser_profile.rs`).
//!
//! Gate map (#1447): covers app::marking_first, app::setup::operation_order
//! and app::program_entry::sequence (the marking phase),
//! app::commands::operation::marking (SetOperationMarking),
//! app::project::marking_version (MARKING_PROJECT_VERSION, over CONTOUR_TAB_PROJECT_VERSION),
//! app::program_entry::positions, app::commands::operation::meta
//! (ReorderOperation), app::project::refuse_before_land.

use flecs_ecs::prelude::*;

use camcraft_app::commands::{
    AddProgramEntry, AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, ReorderOperation,
    SetOperationMarking, SetStock,
};
use camcraft_app::operation::{retype_params, AfterOperation, LaserOp, OpParams, OpType, SrcRef};
use camcraft_app::schema::Operation;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::units::{self, Unit};
use camcraft_app::geo2d::Point2;
use camcraft_app::path_picks::PathPick;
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
fn the_flag_is_refused_by_name_and_survives_a_save_at_v105() {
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
    project::open(&again, &text).expect("a v105 file opens");
    assert_eq!(names(setup::operation_order(&again)), ["Mark", "Cut"], "the flag survives the reopen");
}

#[test]
fn a_file_with_a_marking_pass_and_stated_tabs_saves_at_v105_and_round_trips() {
    // #1447 over #7882: stated tab positions step a file to v104, a marking
    // pass to v105. A file with both saves at the higher step, and the
    // reopen keeps the flag and the positions. (`Tabs` becomes a Contour in
    // place, as `turn_into_pocket` does, since the laser machine takes none.)
    const { assert!(project::MARKING_PROJECT_VERSION > project::CONTOUR_TAB_PROJECT_VERSION) };
    let (world, mut h) = cut_then_mark();
    let src = SrcRef::Entity("plate".into());
    h.execute(&world, CreateOperation::new(&world, "Tabs", HEAD, src, OpParams::LaserProfile(laser_op())).expect("op"));
    h.execute(&world, SetOperationMarking::new(&world, "Mark", true).expect("marks"));
    let entity = model::find_by_name(&world, "Tabs").expect("the op");
    let op = model::operation_of(&world, &entity).expect("an operation");
    let mut params = retype_params(&op.params, OpType::Contour.ordinal());
    if let OpParams::Contour { tab_count, .. } = &mut params {
        *tab_count = 1;
    }
    params.path_picks_mut().expect("a contour has picks").tabs = vec![PathPick::xy(Point2::new(10.0, -20.0))];
    entity.entity_view(&world).set(Operation { params, stamp: None, ..op });
    let tabs = |w: &World| -> Vec<Point2> {
        let e = model::find_by_name(w, "Tabs").expect("the contour");
        model::operation_of(w, &e).expect("op").params.path_picks().tabs.iter().map(|k| k.xy).collect()
    };
    let text = project::save_text(&world).expect("saves");
    let saved: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(saved["version"].as_u64(), Some(u64::from(project::MARKING_PROJECT_VERSION)), "both steps: the higher one");
    assert!(text.contains("\"marking\"") && text.contains("\"tabs\""), "both keys are written");
    let again = camcraft_app::world::new_world();
    project::open(&again, &text).expect("a v105 file with tab positions opens");
    assert_eq!(names(setup::operation_order(&again))[0], "Mark", "the flag survives the reopen");
    assert_eq!(tabs(&again), vec![Point2::new(10.0, -20.0)], "the positions survive the reopen");
    assert_eq!(project::save_text(&again).expect("resaves"), text, "the reopened file resaves unchanged");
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
    // flag left on an op whose kind became a mill writes no key and no v105,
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
    // foreign v105 file that does is refused by the op's name - before the
    // first world write (#7822): the open document keeps its units and rows.
    let (world, _h) = cut_then_mark();
    turn_into_pocket(&world, "Mark");
    let mut saved: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("saves")).expect("json");
    saved["version"] = serde_json::json!(project::MARKING_PROJECT_VERSION);
    let entities = saved["entities"].as_array_mut().expect("entities");
    let op = entities.iter_mut().find(|e| e["name"] == "Mark").expect("the op entity");
    op["operation"]["marking"] = serde_json::json!(true);
    let open = camcraft_app::world::new_world();
    units::set(&open, Unit::Inches);
    let _kept = model::spawn(&open, "Keep");
    let before = project::save_text(&open).expect("snapshot of the open document");
    let why = project::open_noted(&open, &saved.to_string()).expect_err("a flagged mill is corrupt").to_string();
    assert!(why.contains("'Mark' states a marking pass"), "{why}");
    assert_eq!(units::of(&open), Unit::Inches, "a refused load keeps the units");
    assert_eq!(project::save_text(&open).expect("after the refusal"), before, "a refused load keeps every row");
}

/// The list rows of the first setup, Pause / Home entries included.
fn rows(world: &World) -> Vec<String> {
    names(program_entry::sequence(world))
}

#[test]
fn a_new_op_and_an_entry_keep_the_users_order_under_a_marking_pass() {
    // #1447: commands that pin positions count them without the phase, so
    // clearing the flag gives back the order the user built.
    let (world, mut h) = cut_then_mark();
    h.execute(&world, SetOperationMarking::new(&world, "Mark", true).expect("marks"));
    let src = SrcRef::Entity("plate".into());
    h.execute(&world, CreateOperation::new(&world, "Cut2", HEAD, src, OpParams::LaserProfile(laser_op())).expect("op"));
    h.execute(&world, AddProgramEntry::new(&world, AfterOperation::ProgramStop, Some("Cut")).expect("an entry"));
    assert_eq!(rows(&world), ["Mark", "Cut", "Pause1", "Cut2"], "the marking pass runs first");
    h.execute(&world, SetOperationMarking::new(&world, "Mark", false).expect("clears"));
    assert_eq!(rows(&world), ["Cut", "Pause1", "Mark", "Cut2"], "the user's order comes back");
}

#[test]
fn a_reorder_among_the_cuts_keeps_the_marking_line_and_a_move_across_it_is_refused() {
    let (world, mut h) = cut_then_mark();
    let src = SrcRef::Entity("plate".into());
    h.execute(&world, CreateOperation::new(&world, "Cut2", HEAD, src, OpParams::LaserProfile(laser_op())).expect("op"));
    h.execute(&world, SetOperationMarking::new(&world, "Mark", true).expect("marks"));
    for (key, target) in [("Cut", "Mark"), ("Mark", "Cut2")] {
        let why = ReorderOperation::new(&world, key, target, false).err().expect("across the marking line").to_string();
        assert!(why.contains("'Mark' is a marking pass") && why.contains("clear its marking flag"), "{why}");
    }
    h.execute(&world, ReorderOperation::new(&world, "Cut2", "Cut", false).expect("among the cuts"));
    assert_eq!(rows(&world), ["Mark", "Cut2", "Cut"]);
    h.execute(&world, SetOperationMarking::new(&world, "Mark", false).expect("clears"));
    assert_eq!(rows(&world), ["Cut2", "Cut", "Mark"], "the move landed in the stored positions only");
}
