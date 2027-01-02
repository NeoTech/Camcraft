//! #6684: the project-file round trip of the 3D Finish boundary pass's own
//! spindle speed (review of #7505). A saved and reopened document keeps
//! `boundary_rpm`, the cached spindle changes and the posted S lines, and
//! its cache stays trusted. A file without the keys (written before
//! #6684) reads as no change: the pass runs at the operation's own speed.
//! A file with the rpm steps the file version (v120), so that an older
//! release refuses it; a change off its move in the file is kept, so that
//! the post refuses the operation by name.
//!
//! Gate map: covers app::project (params, params_impl, entity,
//! spindle_dto), app::operation (finish3d_boundary, params digest),
//! app::posting.
//! Provenance: our own regression; the analytic block fixture of
//! `operations/finish3d_boundary_rpm.rs`; no vendor material consulted.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{self, Height, OpParams, OpStatus, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, posting, project, tools, world};
use flecs_ecs::prelude::World;
use serde_json::Value;

const TOOL: &str = "BN-0600";
/// Not the 9000 rpm of BN-0600, so the posted text tells the two speeds apart.
const PASS_RPM: f64 = 7000.0;

/// The 20 x 20 x 10 mm block, a 3D Finish Parallel with the boundary
/// pass at its own feed and `PASS_RPM`, generated.
fn generated() -> World {
    let world = world::new_world();
    let mut h = History::default();
    let part = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let stock = StockShape::Box { dx: 28.0, dy: 28.0, dz: 12.0 };
    let loc = Location { pos: Point3::new(10.0, 10.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, stock, loc).unwrap());
    let tool = tools::catalog().into_iter().find(|(name, _)| *name == TOOL).unwrap().1;
    h.execute(&world, AddTool::new(&world, TOOL, tool).unwrap());
    let mut p = operation::seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D {
        pattern, tolerance, stepover, clearance_z, top_z, bottom_z, feed, boundary_pass, boundary_feed, boundary_rpm, ..
    } = &mut p
    else {
        panic!("expected the 3D Finish seed");
    };
    (*pattern, *tolerance, *stepover, *feed) = (FinishPattern::Parallel, 0.05, Some(2.0), 800.0);
    (*boundary_pass, *boundary_feed, *boundary_rpm) = (true, Some(250.0), Some(PASS_RPM));
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(18.0), Height::fixed(10.0), Height::fixed(0.0));
    h.execute(&world, CreateOperation::new(&world, "Finish", TOOL, SrcRef::Entity("part".into()), p).unwrap());
    h.execute(&world, GenerateOperation::new(&world, "Finish").unwrap());
    world
}

fn rpm_of(world: &World) -> Option<f64> {
    let op = model::operation_of(world, &model::find_by_name(world, "Finish").unwrap()).unwrap();
    let OpParams::Finish3D { boundary_rpm, .. } = op.params else { panic!("expected a 3D Finish") };
    boundary_rpm
}

fn spindle_of(world: &World) -> Vec<camcraft_app::cl::SpindleChange> {
    model::toolpath_of(world, &model::find_by_name(world, "Finish").unwrap()).expect("a cached path").path.spindle
}

fn status(world: &World) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, "Finish").unwrap())
}

/// The S and dwell lines of the posted program (the default post).
fn s_lines(world: &World) -> Vec<String> {
    let posted = posting::post_setup_unwritten(world).expect("the program posts");
    posted.program.lines().filter(|l| l.starts_with('S') || l.starts_with("G4 ")).map(str::to_owned).collect()
}

fn reopened(text: &str) -> World {
    let world = world::new_world();
    project::open(&world, text).expect("the project opens");
    world
}

/// Drop every `boundary_rpm` key, and the `spindle` key of each cached
/// path (an object with `moves`): the file as a reader before #6684 wrote it.
fn strip(v: &mut Value) {
    match v {
        Value::Object(map) => {
            map.remove("boundary_rpm");
            if map.contains_key("moves") {
                map.remove("spindle");
            }
            map.values_mut().for_each(strip);
        }
        Value::Array(items) => items.iter_mut().for_each(strip),
        _ => {}
    }
}

#[test]
fn a_saved_boundary_rpm_reopens_with_its_changes_and_its_s_lines() {
    let world = generated();
    let (changes, posted) = (spindle_of(&world), s_lines(&world));
    assert_eq!(changes.len(), 2, "the pass's speed and the change back: {changes:?}");
    assert_eq!(posted.iter().filter(|l| l.starts_with('S')).count(), 3, "{posted:?}");
    let text = project::save_text(&world).expect("the project saves");

    let back = reopened(&text);
    assert_eq!(rpm_of(&back), Some(PASS_RPM), "the boundary rpm survives the file");
    assert_eq!(status(&back), OpStatus::Ok, "the cache stays trusted after the reopen");
    assert_eq!(spindle_of(&back), changes, "the cached spindle changes survive the file");
    assert_eq!(s_lines(&back), posted, "the reopened cache posts the same S lines");
}

#[test]
fn a_file_without_the_keys_runs_the_pass_at_the_operations_own_speed() {
    let world = generated();
    let tool_s = s_lines(&world)[0].clone();
    let mut file: Value = serde_json::from_str(&project::save_text(&world).unwrap()).unwrap();
    strip(&mut file);
    let text = file.to_string();
    assert!(!text.contains("boundary_rpm"), "the old file states no boundary rpm");

    let old = reopened(&text);
    assert_eq!(rpm_of(&old), None, "an absent key is the operation's own speed");
    assert!(spindle_of(&old).is_empty(), "an absent cache key is no change");
    let mut h = History::default();
    h.execute(&old, GenerateOperation::new(&old, "Finish").unwrap());
    assert!(spindle_of(&old).is_empty(), "the generated path changes no speed");
    assert_eq!(s_lines(&old), [tool_s], "one S line, the operation's own, and no dwell");
}

#[test]
fn a_saved_boundary_rpm_steps_the_file_version_so_an_older_release_refuses_it() {
    let version = |text: &str| serde_json::from_str::<Value>(text).unwrap()["version"].as_u64().unwrap();
    let world = generated();
    let text = project::save_text(&world).unwrap();
    assert_eq!(version(&text), u64::from(project::BOUNDARY_RPM_PROJECT_VERSION), "the rpm steps the file");
    // Each release before the step reads at most v118 (the skipped hatches).
    const { assert!(project::BOUNDARY_RPM_PROJECT_VERSION > project::SKIPPED_HATCH_PROJECT_VERSION) };
    assert_eq!(rpm_of(&reopened(&text)), Some(PASS_RPM), "this build reads its own step");
    // An rpm with the pass off changes no program: no step.
    let mut inert: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(pass_off(&mut inert), 1, "one 3D Finish");
    let inert_world = reopened(&inert.to_string());
    assert_eq!(rpm_of(&inert_world), Some(PASS_RPM), "the inert rpm is kept");
    assert!(project::save_text(&inert_world).is_ok_and(|t| version(&t) < u64::from(project::BOUNDARY_RPM_PROJECT_VERSION)), "pass off: no step");
    let mut file: Value = serde_json::from_str(&text).unwrap();
    strip(&mut file);
    file["version"] = u64::from(project::PROJECT_VERSION).into();
    let old = reopened(&file.to_string());
    assert!(project::save_text(&old).is_ok_and(|t| version(&t) < u64::from(project::BOUNDARY_RPM_PROJECT_VERSION)), "no rpm: no step");
}

/// Move the witness of the first cached spindle change by 1 mm in X.
fn shift_witness(v: &mut Value) -> usize {
    match v {
        Value::Object(map) if map.contains_key("moves") => match map.get_mut("spindle").and_then(|s| s.get_mut(0)) {
            Some(c) => {
                c["from"][0] = (c["from"][0].as_f64().unwrap() + 1.0).into();
                1
            }
            None => 0,
        },
        Value::Object(map) => map.values_mut().map(shift_witness).sum(),
        Value::Array(items) => items.iter_mut().map(shift_witness).sum(),
        _ => 0,
    }
}

/// A file whose change is off its move (an edit by hand, a broken writer):
/// the loader keeps the change, so the post refuses the operation by name
/// and does not cut the pass at the operation's speed without a word.
#[test]
fn a_change_off_its_move_in_the_file_refuses_the_post_by_name() {
    let world = generated();
    let mut file: Value = serde_json::from_str(&project::save_text(&world).unwrap()).unwrap();
    assert_eq!(shift_witness(&mut file), 1, "one cached path with changes");
    let back = reopened(&file.to_string());
    assert_eq!(spindle_of(&back).len(), 2, "both changes are kept: {:?}", spindle_of(&back));
    let why = posting::post_setup_unwritten(&back).expect_err("refused");
    assert!(why.contains("operation Finish: its spindle speed changes do not sit on their moves - refused; generate it again"), "{why}");
}

/// Turn the boundary pass off in each 3D Finish of the file (its rpm kept).
fn pass_off(v: &mut Value) -> usize {
    match v {
        Value::Object(map) if map.contains_key("boundary_rpm") => {
            map.remove("boundary_pass");
            1
        }
        Value::Object(map) => map.values_mut().map(pass_off).sum(),
        Value::Array(items) => items.iter_mut().map(pass_off).sum(),
        _ => 0,
    }
}
