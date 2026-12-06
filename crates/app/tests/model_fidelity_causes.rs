//! Pin cause-specific STEP reduced-fidelity refusals (#4670: #1592, #2733).

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::model_fidelity;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::CoarseCause;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn setup_world(cause: CoarseCause) -> World {
    let world = new_world();
    let mut h = History::default();
    let mesh = cube(Point3::ZERO, Point3::new(20.0, 20.0, 10.0));
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let part = model::find_by_name(&world, "part").expect("part");
    model_fidelity::set_with_reason(&world, &part, Some(0.5), false, cause);
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("catalog");
    h.execute(&world, AddTool::new(&world, "T1", tool).expect("tool"));
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Contour1",
            "T1",
            SrcRef::Entity("part".into()),
            OpParams::Contour {
                tilt: None,
                stock_to_leave: 0.0,
                clearance_z: Height::fixed(10.0),
                retract_z: Height::fixed(8.0),
                top_z: Height::fixed(5.0),
                bottom_z: Height::fixed(0.0),
                stepdown: 2.5,
                feed: 800.0,
                plunge_feed: 200.0,
                climb: true,
                side: Side::Auto,
                lead: Lead::Perpendicular { length: 6.0 },
                tolerance: 0.01,
                tab_count: 0,
                tab_width: 0.0,
                tab_height: 0.0,
                entry: camcraft_app::machining3d::Entry3D::Plunge,
                helix_radius: 1.0,
                blend_turns: false,
                blend_radius: None,
                links: Links::PLANAR,
                chain_overrides: Vec::new(),
                finish: None,
                finish_feed: None,
                picks: Default::default(),
            },
        )
        .expect("op"),
    );
    world
}

#[test]
fn eval_cap_refusal_and_report_name_the_cap_without_advising_facet_budget() {
    let world = setup_world(CoarseCause::EvalCap);
    let err = model_fidelity::verdict_tol(&world).unwrap_err();
    assert!(err.contains("evaluation cap"), "{err}");
    assert!(!err.contains("facet budget"), "must not advise facet budget: {err}");

    let op_e = model::find_by_name(&world, "Contour1").expect("op");
    let op = model::operation_of(&world, &op_e).expect("operation");
    let op_err = model_fidelity::op_problem(&world, "Contour1", &op).expect("refused");
    assert!(op_err.contains("evaluation cap"), "{op_err}");
    assert!(!op_err.contains("facet budget"), "{op_err}");

    let facts = model_fidelity::facts_with_reason(&world, 0.5, false, CoarseCause::EvalCap);
    let note = facts["note"].as_str().unwrap();
    assert!(note.contains("evaluation cap"), "{note}");
    assert!(!note.contains("facet budget"), "{note}");
}

#[test]
fn unmeasured_face_refusal_and_report_name_unmeasured_without_advising_facet_budget() {
    let world = setup_world(CoarseCause::Unmeasured);
    let err = model_fidelity::verdict_tol(&world).unwrap_err();
    assert!(err.contains("curved face could not be measured"), "{err}");
    assert!(!err.contains("facet budget"), "must not advise facet budget: {err}");

    let facts = model_fidelity::facts_with_reason(&world, 0.5, false, CoarseCause::Unmeasured);
    let note = facts["note"].as_str().unwrap();
    assert!(note.contains("curved face could not be measured"), "{note}");
    assert!(!note.contains("facet budget"), "{note}");

    // Round-trip through project save/open keeps CoarseCause::Unmeasured.
    let saved = project::save_text(&world).expect("save");
    let back = new_world();
    project::open(&back, &saved).expect("open");
    let back_err = model_fidelity::verdict_tol(&back).unwrap_err();
    assert!(back_err.contains("curved face could not be measured"), "{back_err}");
    assert!(!back_err.contains("facet budget"), "{back_err}");
}

#[test]
fn general_cause_keeps_the_facet_budget_advice() {
    let world = setup_world(CoarseCause::General);
    let err = model_fidelity::verdict_tol(&world).unwrap_err();
    assert!(err.contains("facet budget"), "{err}");
}
