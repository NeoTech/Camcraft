//! The job, the bar and the checks that the `fixture_in_work*` test files
//! share (#9765: the tests of #9034 moved out of one file over the line
//! limit). Tests only; no test lives here.

#![allow(dead_code)]

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock, TagFixture};
use camcraft_app::fixture_in_work::{FIXTURE_IN_WORK, judge};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;


pub const TOOL: &str = "EM-0600-4FL";

pub fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

pub fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: p(x, y, z), ..Location::default() }
}

pub fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

pub fn block(world: &World) -> SetStock {
    SetStock::new(world, StockShape::Box { dx: 104.0, dy: 24.0, dz: 12.0 }, at(0.0, 0.0, 0.0)).expect("stock")
}

pub fn face_op(world: &World, h: &mut History, name: &str, cut_z: f64) {
    h.execute(world, CreateOperation::new(world, name, TOOL, SrcRef::Stock, face(cut_z)).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// The part 100 x 20, Z 0..10, in its block 104 x 24, Z 0..12, and one
/// face pass at `cut_z` in Setup1.
pub fn job(cut_z: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(p(-50.0, -10.0, 0.0), p(50.0, 10.0, 10.0))));
    h.execute(&world, block(&world));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    face_op(&world, &mut h, "Face1", cut_z);
    (world, h)
}

/// A bar across the part, `long` in Y and 20 wide, from `z0` to `z1`: 12
/// facets, and none of their centres is in the part or in the block when
/// the bar is long.
pub fn bar(world: &World, h: &mut History, long: f64, z0: f64, z1: f64, setup: &str) {
    h.execute(world, ImportModel::from_mesh("bar", cube(p(-10.0, -long / 2.0, z0), p(10.0, long / 2.0, z1))));
    h.execute(world, TagFixture::new(world, "bar", Some(setup)).expect("tag"));
}

pub fn problems(world: &World) -> Vec<String> {
    judge(world).problems
}

/// The refusal of this clause in the post gate's report.
pub fn held(world: &World) -> Vec<String> {
    let report = posting::verification_report(world);
    report.problems.into_iter().filter(|p| p.contains(FIXTURE_IN_WORK)).collect()
}
