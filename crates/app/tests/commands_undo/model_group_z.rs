//! Focused command, refusal, stock, staleness and exact-undo pins for #4725.
//! Provenance: the repository's own command and placement laws.

use super::{op_status, selection_fixture};
use camcraft_app::commands::{
    AlignModelGroupToZPlane, AlignPartToSetup, CreateModelGroup, CreateSetup, EditOperationLinks,
    GenerateOperation, History, ImportModel, MoveModel, SetStock, TagFixture,
};
use camcraft_app::geometry::{Point3, cube, quat_from_axis_angle, quat_from_yaw};
use camcraft_app::model;
use camcraft_app::operation::{OpStatus, SrcRef};
use camcraft_app::schema::{Location, STOCK_NAME};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

fn import_box(history: &mut History, world: &flecs_ecs::prelude::World, name: &str) {
    history.execute(
        world,
        ImportModel::from_mesh(
            name,
            cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 8.0)),
        ),
    );
}

fn place(history: &mut History, world: &flecs_ecs::prelude::World, name: &str, at: Location) {
    history.execute(world, MoveModel::new(world, name, at).expect("place model"));
}

fn location(world: &flecs_ecs::prelude::World, name: &str) -> Location {
    model::find_by_name(world, name)
        .and_then(|entity| model::transform_of(world, &entity))
        .expect("model placement")
}

fn group(history: &mut History, world: &flecs_ecs::prelude::World) -> String {
    let command = CreateModelGroup::new(
        world,
        Some("Base plates"),
        &["Left".to_owned(), "Right".to_owned()],
    )
    .expect("group");
    let key = command.name().to_owned();
    history.execute(world, command);
    key
}

#[test]
fn every_member_translates_once_and_one_undo_restores_members_and_stock() {
    let world = new_world();
    let mut history = History::default();
    import_box(&mut history, &world, "Left");
    import_box(&mut history, &world, "Right");
    let left = Location {
        pos: Point3::new(11.0, 12.0, 5.0),
        ..Location::default()
    };
    let right = Location {
        pos: Point3::new(23.0, 24.0, -3.0),
        rot: quat_from_yaw(0.4),
    };
    place(&mut history, &world, "Left", left);
    place(&mut history, &world, "Right", right);
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::FromModel {
                source: "Left".to_owned(),
            },
            Location::default(),
        )
        .expect("following stock"),
    );
    let key = group(&mut history, &world);
    let stock_before = location(&world, STOCK_NAME);

    let command =
        AlignModelGroupToZPlane::new(&world, &key, None).expect("prepare group alignment");
    assert_eq!(command.move_count(), 2);
    assert_eq!(command.members()[0].lower_z, 5.0);
    assert_eq!(command.members()[0].z_delta, -5.0);
    assert_eq!(command.members()[0].following_stock, vec![STOCK_NAME]);
    assert_eq!(command.members()[1].lower_z, -3.0);
    assert_eq!(command.members()[1].z_delta, 3.0);
    assert_eq!(
        location(&world, "Left"),
        left,
        "construction writes nothing"
    );
    assert_eq!(
        location(&world, "Right"),
        right,
        "construction writes nothing"
    );

    history.execute(&world, command);
    let left_after = location(&world, "Left");
    let right_after = location(&world, "Right");
    assert_eq!(
        [left_after.pos.x, left_after.pos.y, left_after.pos.z],
        [11.0, 12.0, 0.0]
    );
    assert_eq!(
        [right_after.pos.x, right_after.pos.y, right_after.pos.z],
        [23.0, 24.0, 0.0]
    );
    assert_eq!(left_after.rot, left.rot, "Left keeps its exact rotation");
    assert_eq!(right_after.rot, right.rot, "Right keeps its exact rotation");
    assert_eq!(location(&world, STOCK_NAME).pos.z, stock_before.pos.z - 5.0);

    assert!(history.undo(&world), "the whole group is one history step");
    assert_eq!(location(&world, "Left"), left);
    assert_eq!(location(&world, "Right"), right);
    assert_eq!(location(&world, STOCK_NAME), stock_before);
    assert!(history.redo(&world));
    assert_eq!(location(&world, "Left"), left_after);
    assert_eq!(location(&world, "Right"), right_after);

    let error = AlignModelGroupToZPlane::new(&world, &key, None)
        .err()
        .expect("a second alignment moves nothing");
    assert!(error.to_string().contains("already on setup Z=0"), "{error}");

    // One member off the plane is enough: the group aligns again.
    let raised = Location { pos: Point3::new(11.0, 12.0, 2.0), ..left_after };
    place(&mut history, &world, "Left", raised);
    let command = AlignModelGroupToZPlane::new(&world, &key, None).expect("one member is off Z=0");
    history.execute(&world, command);
    assert_eq!(location(&world, "Left"), left_after);
}

#[test]
fn one_invalid_lower_face_refuses_every_member_before_history_or_world_changes() {
    let world = new_world();
    let mut history = History::default();
    import_box(&mut history, &world, "Left");
    import_box(&mut history, &world, "Right");
    let left = Location {
        pos: Point3::new(3.0, 4.0, 6.0),
        ..Location::default()
    };
    let right = Location {
        pos: Point3::new(7.0, 8.0, 9.0),
        rot: camcraft_app::geometry::quat_from_axis_angle(0, 0.5_f64.to_radians()),
    };
    place(&mut history, &world, "Left", left);
    place(&mut history, &world, "Right", right);
    let key = group(&mut history, &world);
    let depth = history.done_len();

    let error = AlignModelGroupToZPlane::new(&world, &key, None)
        .err()
        .expect("the tilted member must refuse");
    assert!(error.to_string().contains("Right"), "{error}");
    assert!(error.to_string().contains("support face"), "{error}");
    assert_eq!(history.done_len(), depth);
    assert_eq!(location(&world, "Left"), left);
    assert_eq!(location(&world, "Right"), right);

    let empty = CreateModelGroup::new(&world, Some("Empty"), &[]).expect("empty group");
    let empty_key = empty.name().to_owned();
    history.execute(&world, empty);
    let error = AlignModelGroupToZPlane::new(&world, &empty_key, None)
        .err()
        .expect("empty group");
    assert!(error.to_string().contains("no members"), "{error}");
}

#[test]
fn group_alignment_keeps_move_model_staleness_and_exact_undo() {
    let (world, mut history, _) = selection_fixture();
    let at = Location {
        pos: Point3::new(0.0, 0.0, 5.0),
        ..Location::default()
    };
    history.execute(
        &world,
        MoveModel::new(&world, "part", at).expect("raise part"),
    );
    let command = CreateModelGroup::new(&world, Some("One"), &["part".to_owned()]).expect("group");
    let key = command.name().to_owned();
    history.execute(&world, command);
    history.execute(
        &world,
        EditOperationLinks::new(&world, "G1", None, Some(SrcRef::Entity("part".to_owned())))
            .expect("source part"),
    );
    history.execute(
        &world,
        GenerateOperation::new(&world, "G1").expect("generate"),
    );
    assert_eq!(op_status(&world, "G1"), OpStatus::Ok);

    history.execute(
        &world,
        AlignModelGroupToZPlane::new(&world, &key, None).expect("align"),
    );
    assert_eq!(op_status(&world, "G1"), OpStatus::Stale);
    assert_eq!(location(&world, "part").pos.z, 0.0);
    assert!(history.undo(&world));
    assert_eq!(op_status(&world, "G1"), OpStatus::Ok);
    assert_eq!(location(&world, "part"), at);
}

#[test]
fn an_active_setup_turn_maps_only_setup_z_and_keeps_the_model_rotation() {
    let world = new_world();
    let mut history = History::default();
    import_box(&mut history, &world, "Left");
    let original = Location {
        pos: Point3::new(9.0, 11.0, 7.0),
        ..Location::default()
    };
    place(&mut history, &world, "Left", original);
    history.execute(
        &world,
        CreateSetup::new(&world, Some("Setup1"), None).expect("setup"),
    );
    let alignment = Location {
        pos: Point3::new(2.0, 3.0, 4.0),
        rot: quat_from_axis_angle(0, std::f64::consts::FRAC_PI_2),
    };
    history.execute(
        &world,
        AlignPartToSetup::new(&world, "Setup1", Some(alignment)).expect("turn setup"),
    );
    let group_command =
        CreateModelGroup::new(&world, Some("Turned"), &["Left".to_owned()]).expect("group");
    let key = group_command.name().to_owned();
    history.execute(&world, group_command);
    let entity = model::find_by_name(&world, "Left").expect("Left");
    let before =
        camcraft_app::setup_align::facets_in(&world, &entity, Some("Setup1")).expect("setup mesh");

    let command = AlignModelGroupToZPlane::new(&world, &key, None).expect("setup-frame alignment");
    assert_eq!(command.setup(), Some("Setup1"));
    history.execute(&world, command);
    let after =
        camcraft_app::setup_align::facets_in(&world, &entity, Some("Setup1")).expect("setup mesh");
    for (old, new) in before.iter().zip(&after) {
        for (a, b) in [(old.a, new.a), (old.b, new.b), (old.c, new.c)] {
            assert!((a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9);
        }
    }
    let lower = after
        .iter()
        .flat_map(|triangle| [triangle.a.z, triangle.b.z, triangle.c.z])
        .fold(f64::INFINITY, f64::min);
    assert!((lower - 0.0).abs() < 1e-9, "lower setup Z: {lower}");
    assert_eq!(location(&world, "Left").rot, original.rot);
}

#[test]
fn fixture_clash_warning_survives_the_all_member_command() {
    let world = new_world();
    let mut history = History::default();
    import_box(&mut history, &world, "Left");
    import_box(&mut history, &world, "Clamp");
    place(
        &mut history,
        &world,
        "Left",
        Location {
            pos: Point3::new(0.0, 0.0, 5.0),
            ..Location::default()
        },
    );
    history.execute(
        &world,
        TagFixture::new(&world, "Clamp", None).expect("fixture"),
    );
    let group_command =
        CreateModelGroup::new(&world, Some("Clash"), &["Left".to_owned()]).expect("group");
    let key = group_command.name().to_owned();
    history.execute(&world, group_command);

    let command =
        AlignModelGroupToZPlane::new(&world, &key, None).expect("warning is not a refusal");
    assert_eq!(command.members()[0].warnings.len(), 1);
    let warning = command.members()[0].warnings[0].clone();
    assert!(warning.contains("Clamp"), "{warning}");
}
