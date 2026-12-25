//! #8790: the carried stock does not go past a block that the user set.
//! A setup without an operation is stepped over only when its block is a
//! copy that nobody edited (#8737, setup_stock_skip_empty). These are the
//! probes A, B and C of review 6503871464, the copy that is the last block of
//! its chain, and the setups that the simulation passes on the way (#8770).
//! Provenance: our own fixtures after the rows of the review.
//! Gate map (#8790): covers app::setup_stock (carried_origin::walk,
//! carried_origin_stock, effective_stock_aabb), app::commands, app::operation.
//! Lane shape: all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, DeleteEntity, GenerateOperation, History, ImportModel,
    RegenerateProgram, SetSetupMachine, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, HeightReference as R, OpParams, OpStatus, SrcRef, status_of};
use camcraft_app::schema::Location;
use camcraft_app::setup;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL";

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6
}

fn face(clearance: Height, cut: Height) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: clearance,
        cut_z: cut,
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// The part of the issue (60x60x16) and one tool.
fn document() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    (world, h)
}

/// A new setup is the active one, so the next command works in it.
fn add_setup(world: &World, h: &mut History, name: &str, from: Option<&str>, flip: bool) {
    h.execute(world, CreateSetup::new(world, Some(name), from).expect("setup"));
    if flip {
        h.execute(world, AlignPartToSetup::preset(world, name, AlignPreset::FlipX).expect("flip"));
    }
}

/// A 60x60 block in the active setup, from `bottom` up.
fn block(world: &World, h: &mut History, bottom: f64, height: f64) {
    let at = Location { pos: Point3::new(0.0, 0.0, bottom), ..Default::default() };
    let shape = StockShape::Box { dx: 60.0, dy: 60.0, dz: height };
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

fn cut(world: &World, h: &mut History, op: &str, clearance: Height, at: Height) {
    h.execute(world, CreateOperation::new(world, op, TOOL, SrcRef::Stock, face(clearance, at)).expect("create"));
    h.execute(world, GenerateOperation::new(world, op).expect("generate"));
    let e = model::find_by_name(world, op).expect("op");
    assert_eq!(status_of(world, &e), OpStatus::Ok, "{op} generates");
}

/// Setup2 is flipped, has "Its own stock", a 46 mm block and no operation.
/// In the frame of Setup1 and Setup3 its top is at Z 44 (z reads 16 - z).
fn set_block_in_the_middle(world: &World, h: &mut History) {
    add_setup(world, h, "Setup2", None, true);
    h.execute(world, SetSetupStockSource::new(world, "Setup2", StockSource::Own).expect("own stock"));
    block(world, h, -28.0, 46.0);
}

/// Setup3 takes what Setup2 leaves. Its Face stands on the block of Setup2,
/// before and after the operation exists: path Z 43.5 to 49.
fn setup3_stands_on_the_set_block(world: &World, h: &mut History) {
    add_setup(world, h, "Setup3", None, false);
    assert_eq!(setup_stock::effective(world, "Setup3"), Some(StockSource::FromPrevious));
    let on_the_block = |when: &str| {
        let (origin, b, _) = setup_stock::carried_origin_stock(world, Some("Setup3")).expect("carried origin");
        assert_eq!(origin, "Setup2", "{when}");
        assert!(near(b.min.z, -2.0) && near(b.max.z, 44.0), "{when}: Z -2..44: {b:?}");
    };
    on_the_block("before the operation");
    cut(world, h, "Face3", Height::of(R::TopOfStock, 5.0), Height::of(R::TopOfStock, -0.5));
    on_the_block("after the operation");
    let e = model::find_by_name(world, "Face3").expect("Face3");
    let path = model::toolpath_of(world, &e).expect("path");
    let z = |f: fn(f64, f64) -> f64, from: f64| path.path.moves.iter().map(|m| m.to.z).fold(from, f);
    let (low, high) = (z(f64::min, f64::INFINITY), z(f64::max, f64::NEG_INFINITY));
    assert!(near(low, 43.5) && near(high, 49.0), "path Z 43.5 to 49, not inside the block: {low} to {high}");
}

/// Probe A: Setup1 has a Face.
#[test]
fn a_block_that_the_user_set_stops_the_carry_without_an_operation() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    block(&world, &mut h, -2.0, 26.0);
    cut(&world, &mut h, "Face1", Height::fixed(30.0), Height::fixed(16.0));
    set_block_in_the_middle(&world, &mut h);
    setup3_stands_on_the_set_block(&world, &mut h);
}

/// Probe B: no setup before Setup3 has an operation. The origin does not
/// move when the Face of Setup3 is created.
#[test]
fn a_set_block_stays_the_origin_when_the_first_operation_comes_after_it() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    block(&world, &mut h, -2.0, 26.0);
    set_block_in_the_middle(&world, &mut h);
    setup3_stands_on_the_set_block(&world, &mut h);
}

/// Probe C: Setup1 has no stock and no operation. The job generates on the
/// block of Setup2, the only block there is.
#[test]
fn a_first_setup_without_a_stock_does_not_take_the_block_away() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    assert!(setup::stock_entity(&world, Some("Setup1")).is_none(), "the fixture: Setup1 has no stock");
    set_block_in_the_middle(&world, &mut h);
    setup3_stands_on_the_set_block(&world, &mut h);
}

/// Setup2 holds a copy that nobody edited, and the stock that it was copied
/// from is deleted: no setup behind the copy has a block, so the copy is
/// the block.
#[test]
fn an_unedited_copy_is_the_block_when_no_setup_before_it_has_one() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    block(&world, &mut h, -2.0, 26.0);
    add_setup(&world, &mut h, "Setup2", Some("Setup1"), false);
    let source = setup::stock_entity_name(&world, Some("Setup1"));
    h.execute(&world, DeleteEntity::new(&world, &source).expect("delete the stock of Setup1"));
    assert!(!setup_stock::has_declared_stock(&world, Some("Setup2")), "the fixture: Setup2 has a copy");
    add_setup(&world, &mut h, "Setup3", None, true);
    cut(&world, &mut h, "Face3", Height::of(R::TopOfStock, 5.0), Height::of(R::TopOfStock, -0.5));
    let (origin, b, _) = setup_stock::carried_origin_stock(&world, Some("Setup3")).expect("carried origin");
    assert_eq!(origin, "Setup2");
    assert!(near(b.min.z, -8.0) && near(b.max.z, 18.0), "the copy, flipped: {b:?}");
}

/// The edges are checked in program order from the origin on: a machine
/// change after the block that the user set is refused, and Setup1, which
/// cuts before that block, is no edge of the carry.
#[test]
fn a_machine_change_after_a_set_block_is_refused() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    block(&world, &mut h, -2.0, 26.0);
    cut(&world, &mut h, "Face1", Height::fixed(30.0), Height::fixed(16.0));
    set_block_in_the_middle(&world, &mut h);
    add_setup(&world, &mut h, "Setup3", None, false);
    assert!(setup_stock::effective_stock_aabb(&world, Some("Setup3")).is_some(), "the control: one machine");
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", "VMC 3-axis").expect("machine"));
    assert!(setup_stock::effective_stock_aabb(&world, Some("Setup3")).is_some(), "Setup1 is before the origin");
    h.undo(&world);
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup3", "VMC 3-axis").expect("machine"));
    assert!(setup_stock::effective_stock_aabb(&world, Some("Setup3")).is_none(), "a machine change is refused");
}

/// The heights and the simulation read the same block in `setup`: X and Y.
fn both_read(world: &World, setup: &str, origin: &str, x: [f64; 2]) {
    let (from, b, _) = setup_stock::carried_origin_stock(world, Some(setup)).expect("carried origin");
    let sim = setup_stock::incoming(world, setup).expect("the simulation");
    assert_eq!(from, origin);
    assert!(near(b.min.x, x[0]) && near(b.max.x, x[1]), "the heights: X {x:?}: {b:?}");
    assert!(near(sim.min[0], x[0]) && near(sim.max[0], x[1]), "the simulation: X {x:?}: {sim:?}");
}

/// The stock of Setup1 becomes 90 mm wide at X 10: X -35 to 55, Z from -2.
fn grow_setup1(world: &World, h: &mut History, height: f64) {
    h.execute(world, ActivateSetup::new(world, Some("Setup1")).expect("Setup1"));
    let at = Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() };
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 90.0, dy: 70.0, dz: height }, at).expect("grow"));
    h.execute(world, RegenerateProgram::new(world));
}

/// "Its own stock" in a different hold is a new block for the simulation,
/// also when the block is a copy that nobody edited. The heights stop there.
#[test]
fn an_own_stock_in_a_different_hold_is_the_block_of_both_reads() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    block(&world, &mut h, -2.0, 26.0);
    cut(&world, &mut h, "Face1", Height::fixed(30.0), Height::fixed(16.0));
    add_setup(&world, &mut h, "Setup2", Some("Setup1"), true);
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own stock"));
    assert!(!setup_stock::has_declared_stock(&world, Some("Setup2")), "the fixture: Setup2 has a copy");
    grow_setup1(&world, &mut h, 26.0);
    add_setup(&world, &mut h, "Setup3", None, false);
    both_read(&world, "Setup3", "Setup2", [-30.0, 30.0]);
}

/// No setup before Setup4 has an operation, and Setup2 holds an old copy in
/// the hold of Setup1. The simulation starts on the block of Setup1, with its
/// full height: the copy is no block, and it clips nothing.
#[test]
fn the_simulation_starts_on_the_block_that_the_heights_stand_on() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    block(&world, &mut h, -2.0, 26.0);
    add_setup(&world, &mut h, "Setup2", Some("Setup1"), false);
    add_setup(&world, &mut h, "Setup3", Some("Setup2"), true);
    grow_setup1(&world, &mut h, 30.0);
    add_setup(&world, &mut h, "Setup4", None, false);
    cut(&world, &mut h, "Face4", Height::of(R::TopOfStock, 5.0), Height::of(R::TopOfStock, -0.5));
    both_read(&world, "Setup4", "Setup1", [-35.0, 55.0]);
    let sim = setup_stock::incoming(&world, "Setup4").expect("the simulation");
    assert!(near(sim.min[2], -2.0) && near(sim.max[2], 28.0), "Z -2 to 28: {sim:?}");
    // A clip to the copy takes 60 x 60 x 4 off, and leaves a rim of the full height.
    let whole = 90.0 * 70.0 * 30.0;
    assert!((sim.volume - whole).abs() <= 0.02 * whole, "the whole block, {whole}: {sim:?}");
}

/// Setup3 has the hold of Setup1 and an old copy, and Setup2 between them is
/// turned over on another machine. The stock goes through Setup2, so the two
/// reads refuse the machine change, and neither clips past it.
#[test]
fn a_machine_change_in_an_empty_setup_between_is_refused_by_both_reads() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    block(&world, &mut h, -2.0, 26.0);
    cut(&world, &mut h, "Face1", Height::fixed(30.0), Height::fixed(16.0));
    add_setup(&world, &mut h, "Setup2", Some("Setup1"), true);
    add_setup(&world, &mut h, "Setup3", Some("Setup1"), false);
    assert_eq!(setup_stock::effective(&world, "Setup3"), Some(StockSource::FromPrevious));
    grow_setup1(&world, &mut h, 26.0);
    both_read(&world, "Setup3", "Setup1", [-35.0, 55.0]);
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "VMC 3-axis").expect("machine"));
    let why = setup_stock::incoming(&world, "Setup3").expect_err("the simulation refuses");
    assert!(why.contains("the setups are on different machines"), "{why}");
    assert!(setup_stock::effective_stock_aabb(&world, Some("Setup3")).is_none(), "the heights refuse too");
}

/// An old copy in Setup2 is left out of the way only on the machine of Setup1.
/// On another one the two reads refuse the machine change by name.
#[test]
fn an_old_copy_on_another_machine_is_not_left_out() {
    let (world, mut h) = document();
    add_setup(&world, &mut h, "Setup1", None, false);
    block(&world, &mut h, -2.0, 26.0);
    cut(&world, &mut h, "Face1", Height::fixed(30.0), Height::fixed(16.0));
    add_setup(&world, &mut h, "Setup2", Some("Setup1"), false);
    add_setup(&world, &mut h, "Setup3", Some("Setup2"), true);
    add_setup(&world, &mut h, "Setup4", None, false);
    grow_setup1(&world, &mut h, 26.0);
    both_read(&world, "Setup4", "Setup1", [-35.0, 55.0]);
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "VMC 3-axis").expect("machine"));
    let why = setup_stock::incoming(&world, "Setup4").expect_err("the simulation refuses");
    assert!(why.contains("the setups are on different machines"), "{why}");
    assert!(setup_stock::effective_stock_aabb(&world, Some("Setup4")).is_none(), "the heights refuse too");
}
