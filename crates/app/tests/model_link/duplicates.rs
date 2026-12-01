//! #5127: several models linked to one path update as one history entry.
//! Provenance: CamCraft's own linked-model fixtures.

use super::{Dir, imported, source_of};
use camcraft_app::commands::{
    DuplicateModel, ImportModel, LinkedModelUpdate, MoveModel, SetModelSource,
};
use camcraft_app::geometry::{Mesh, Point3, quat_from_yaw};
use camcraft_app::model;
use camcraft_app::schema::Location;

fn revision(world: &flecs_ecs::prelude::World, name: &str) -> u64 {
    model::find_by_name(world, name).map_or(0, |entity| model::rev_of(world, &entity))
}

fn pose(world: &flecs_ecs::prelude::World, name: &str) -> Location {
    model::find_by_name(world, name)
        .and_then(|entity| model::transform_of(world, &entity))
        .expect(name)
}

#[test]
fn one_parsed_file_updates_every_linked_model_as_one_undo_step() {
    let dir = Dir::new("duplicate-batch");
    let (world, mut history) = imported(&dir);
    history.execute(
        &world,
        DuplicateModel::new(&world, "part", None).expect("duplicate"),
    );
    history.execute(
        &world,
        MoveModel::new(
            &world,
            "part (2)",
            Location {
                pos: Point3::new(4.0, 5.0, 6.0),
                rot: quat_from_yaw(0.4),
            },
        )
        .expect("move copy"),
    );
    let poses = [pose(&world, "part"), pose(&world, "part (2)")];

    let parsed = ImportModel::new(&dir.part()).expect("parse once");
    let plan = LinkedModelUpdate::new(&world, &parsed, &dir.part(), None)
        .expect("validated plan")
        .expect("two targets");
    assert_eq!(plan.names(), ["part".to_string(), "part (2)".to_string()]);
    history.execute(&world, plan.into_command());
    assert_eq!(revision(&world, "part"), 2);
    assert_eq!(revision(&world, "part (2)"), 2);
    assert_eq!([pose(&world, "part"), pose(&world, "part (2)")], poses);

    assert!(history.undo(&world));
    assert_eq!(revision(&world, "part"), 1);
    assert_eq!(revision(&world, "part (2)"), 1);
    assert_eq!([pose(&world, "part"), pose(&world, "part (2)")], poses);
    assert!(history.redo(&world));
    assert_eq!(revision(&world, "part"), 2);
    assert_eq!(revision(&world, "part (2)"), 2);
}

#[test]
fn linked_batch_preserves_each_link_text_and_leaves_unlinked_copies_unchanged() {
    let dir = Dir::new("duplicate-links");
    let (world, mut history) = imported(&dir);
    history.execute(
        &world,
        DuplicateModel::new(&world, "part", None).expect("duplicate"),
    );
    let project = dir.0.join("job.camproj");
    for name in ["part", "part (2)"] {
        let entity = model::find_by_name(&world, name).expect(name);
        let mut source = source_of(&world, name).expect("linked");
        source.path = "part.stl".to_string();
        camcraft_app::model_source::set(&world, &entity, Some(&source));
    }

    history.execute(
        &world,
        SetModelSource::unlink(&world, "part (2)").expect("unlink copy"),
    );
    let parsed = ImportModel::new(&dir.part()).expect("parse");
    let plan = LinkedModelUpdate::new(&world, &parsed, &dir.part(), Some(&project))
        .expect("plan")
        .expect("one target");
    assert_eq!(plan.names(), ["part".to_string()]);
    history.execute(&world, plan.into_command());
    assert_eq!(revision(&world, "part"), 2);
    assert_eq!(revision(&world, "part (2)"), 1);
    assert_eq!(
        source_of(&world, "part").map(|source| source.path),
        Some("part.stl".to_string())
    );
    assert_eq!(source_of(&world, "part (2)"), None);
    assert!(history.undo(&world));
    assert_eq!(revision(&world, "part"), 1);
    assert_eq!(revision(&world, "part (2)"), 1);
}

#[test]
fn a_refused_target_rejects_the_complete_linked_batch_before_any_write() {
    let dir = Dir::new("duplicate-invalid-batch");
    let (world, mut history) = imported(&dir);
    history.execute(
        &world,
        DuplicateModel::new(&world, "part", None).expect("duplicate"),
    );
    let mut parsed = ImportModel::from_mesh("part", Mesh::from_facets(Vec::new()));
    parsed.source = source_of(&world, "part");
    let error = LinkedModelUpdate::new(&world, &parsed, &dir.part(), None)
        .err()
        .expect("empty mesh is refused");
    assert!(error.to_string().contains("empty geometry"), "{error}");
    assert_eq!(revision(&world, "part"), 1);
    assert_eq!(revision(&world, "part (2)"), 1);
}
