//! #5172: the per-operation spindle speed override saves and loads
//! whole, steps the file above the unconditional version, and leaves a
//! file without an override at its old version.
//! Provenance: our own file format (`project/file.rs`).
//!
//! Gate map: covers app::project (wire, apply, file, validate).

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, History, SetStock};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, SrcRef, seed_params};
use camcraft_app::project::{self, OP_SPINDLE_RPM_PROJECT_VERSION, PROJECT_VERSION};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn with_face(spindle_rpm: Option<f64>) -> World {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 50.0, dz: 10.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let params = seed_params(OpType::Face.ordinal());
    h.execute(
        &world,
        CreateOperation::with_spindle_rpm(&world, "F1", "EM-0400-2FL", SrcRef::Stock, params, spindle_rpm, false)
            .expect("create"),
    );
    world
}

fn version(text: &str) -> u64 {
    serde_json::from_str::<serde_json::Value>(text).expect("json")["version"].as_u64().expect("version")
}

fn op_rpm(world: &World) -> Option<f64> {
    let e = model::find_by_name(world, "F1").expect("op");
    model::operation_of(world, &e).expect("operation").spindle_rpm
}

#[test]
fn op_spindle_rpm_round_trips_and_steps_the_version() {
    let world = with_face(Some(5400.0));
    let text = project::save_text(&world).expect("save");
    assert_eq!(version(&text), u64::from(OP_SPINDLE_RPM_PROJECT_VERSION), "override steps the file version");
    let back = new_world();
    project::open(&back, &text).expect("open");
    assert_eq!(op_rpm(&back), Some(5400.0));
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical round trip");
}

#[test]
fn an_operation_without_spindle_rpm_keeps_its_version_and_keys() {
    let world = with_face(None);
    let text = project::save_text(&world).expect("save");
    assert_eq!(version(&text), u64::from(PROJECT_VERSION), "no override, no version step");
    assert!(!text.contains("spindle_rpm"), "no spindle_rpm key written when blank: {text}");
    let back = new_world();
    project::open(&back, &text).expect("open");
    assert_eq!(op_rpm(&back), None);
}

#[test]
fn an_older_reader_cannot_read_an_op_spindle_rpm_file() {
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > PROJECT_VERSION) };
    const { assert!(project::NEWEST_PROJECT_VERSION >= OP_SPINDLE_RPM_PROJECT_VERSION) };
    let world = with_face(Some(4200.0));
    let text = project::save_text(&world).expect("save");
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    let future = project::NEWEST_PROJECT_VERSION + 1;
    doc["version"] = future.into();
    match project::open(&new_world(), &doc.to_string()) {
        Err(project::ProjectError::UnsupportedVersion(v)) if v == future => {}
        other => panic!("expected UnsupportedVersion({future}), got {other:?}"),
    }
}

#[test]
fn a_downgraded_op_spindle_rpm_file_keeps_its_override_and_restores_the_barrier() {
    let world = with_face(Some(6100.0));
    let text = project::save_text(&world).expect("save");
    assert!(version(&text) > u64::from(PROJECT_VERSION));
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    doc["version"] = PROJECT_VERSION.into();
    let back = new_world();
    project::open(&back, &doc.to_string()).expect("current reader keeps spindle_rpm");
    assert_eq!(op_rpm(&back), Some(6100.0));
    let saved = project::save_text(&back).expect("save restored");
    assert!(version(&saved) > u64::from(PROJECT_VERSION), "spindle_rpm restores the barrier");
}

#[test]
fn corrupt_op_spindle_rpm_is_refused() {
    let world = with_face(Some(5400.0));
    let text = project::save_text(&world).expect("save");
    let bad = text.replace("5400.0", "-50.0");
    assert!(
        matches!(project::open(&new_world(), &bad), Err(project::ProjectError::Corrupt(_))),
        "negative spindle_rpm must be refused as Corrupt"
    );
    let mut h = History::default();
    let e = model::find_by_name(&world, "F1").expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    assert!(matches!(op.params, OpParams::Face { .. }));
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "F1", None).expect("clear"));
    assert_eq!(op_rpm(&world), None);
}
