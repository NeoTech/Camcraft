//! `operation::faced_plane`: the plane that the whole-top Faces of a setup
//! leave, for the view that draws the stock as left. Display only.
//!
//! Provenance: our own synthetic fixture (a 40 x 40 x 22 block); no vendor material.
//!
//! Gate map: covers app::operation (faced_plane).
//! Lane shape: all tests here run in milliseconds.

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef, faced_plane};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

fn bench() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 22.0 }, Default::default()).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog");
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 15.0))));
    (world, history)
}

fn face(cut: f64, floor_stock: f64) -> OpParams {
    OpParams::Face {
        floor_stock,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn add_face(world: &World, history: &mut History, name: &str, cut: f64, floor_stock: f64) {
    let op = CreateOperation::new(world, name, "EM-0600-4FL", SrcRef::Stock, face(cut, floor_stock)).unwrap_or_else(|e| panic!("{e:?}"));
    history.execute(world, op);
}

#[test]
fn no_face_leaves_no_plane() {
    let (world, _h) = bench();
    assert_eq!(faced_plane(&world, None, None), None);
}

#[test]
fn a_face_leaves_its_cut_plane_and_only_for_the_operations_after_it() {
    let (world, mut h) = bench();
    add_face(&world, &mut h, "Face1", 20.0, 0.0);
    assert_eq!(faced_plane(&world, None, None), Some(20.0));
    assert_eq!(faced_plane(&world, None, Some("Face1")), None, "before the Face the stock is whole");
    assert_eq!(faced_plane(&world, None, Some("Pocket1")), Some(20.0), "a later operation stands on it");
}

#[test]
fn the_lowest_face_wins() {
    let (world, mut h) = bench();
    add_face(&world, &mut h, "Face1", 20.0, 0.0);
    assert_eq!(faced_plane(&world, None, None), Some(20.0));
    add_face(&world, &mut h, "Face2", 18.0, 0.0);
    assert_eq!(faced_plane(&world, None, None), Some(18.0));
    assert_eq!(faced_plane(&world, None, Some("Face2")), Some(20.0), "before Face2 only Face1 has cut");
}
