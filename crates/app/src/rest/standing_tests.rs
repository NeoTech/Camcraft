//! #8911: a setup probe in a file that was saved before the walk started on the
//! block of a setup with no operation.
//! Provenance: our own blocks, our own numbers.

use super::*;
use crate::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetSetupProbeWorkOffset, SetSetupStockSource, SetSetupWorkOffset, SetStock,
};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::model;
use crate::operation::{Height, HeightReference, OpParams, OpStatus, SrcRef, status_of};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;

fn block(world: &World, h: &mut History, setup: &str, dz: f64) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 60.0, dy: 60.0, dz }, Default::default()).expect("a block"));
}

fn drill() -> OpParams {
    let above = |dz| Height::of(HeightReference::TopOfStock, dz);
    let hole = Hole { xy: Point2::new(-15.0, 0.0), radius: 2.0, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false };
    OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: above(10.0), retract_z: Some(above(4.0)),
        top_z: above(0.0), bottom_z: None, cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 180.0, plunge_feed: 180.0,
        holes: vec![hole], cross: Vec::new(), picks: Default::default(), deep_peck: None,
    }
}

/// Setup1 (a Drill), Setup2 (turned, no operation), Setup3 (a Drill) and Setup4
/// (the probe). Each has its own block of 20, and the last three are one hold.
fn job() -> (World, History) {
    let (world, mut h) = (crate::world::new_world(), History::default());
    for name in ["PRB-0400", "DR-0400"] {
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    block(&world, &mut h, "Setup1", 20.0);
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 5.0))));
    for (from, name) in [("Setup1", "Setup2"), ("Setup2", "Setup3"), ("Setup3", "Setup4")] {
        h.execute(&world, CreateSetup::new(&world, None, Some(from)).expect("the next setup"));
        if name == "Setup2" {
            h.execute(&world, AlignPartToSetup::angles(&world, name, [0.0, 0.0, 90.0]).expect("turn"));
        }
        if crate::setup_stock::effective(&world, name) != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::Own).expect("its own stock"));
        }
        block(&world, &mut h, name, 20.0);
    }
    for (setup, name) in [("Setup1", "Drill1"), ("Setup3", "Drill3")] {
        h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
        h.execute(&world, CreateOperation::new(&world, name, "DR-0400", SrcRef::Stock, drill()).expect("drill"));
    }
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup4", Some(1)).expect("G55"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup4"), true).expect("the probe"));
    for name in ["Drill1", "Drill3", "ProbeWCS1"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generates"));
    }
    (world, h)
}

/// The stamps of the version before #8908 and of this one.
fn stamps(world: &World) -> [Option<crate::operation::GenStamp>; 2] {
    let e = model::find_by_name(world, "ProbeWCS1").expect("the probe");
    let op = model::operation_of(world, &e).expect("op");
    [true, false].map(|before| {
        BEFORE_8908.set(before);
        let stamp = crate::operation::current_stamp(world, &op.tool, &op.src, &op.params, "ProbeWCS1", op.setup.as_deref());
        BEFORE_8908.set(false);
        assert!(stamp.is_some());
        stamp
    })
}

fn set_clearance(world: &World, h: &mut History, z: f64) {
    let mut params = model::operation_of(world, &model::find_by_name(world, "ProbeWCS1").expect("the probe")).expect("op").params;
    if let OpParams::Probe { clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(z);
    }
    h.execute(world, crate::commands::EditOperationParams::new(world, "ProbeWCS1", params).expect("a clearance"));
}

/// The path touches at 20 and 15 is real: the block of Setup2 is lower, and the
/// version before #8911 did not read it. Its file must not post that height.
#[test]
fn a_height_from_before_the_empty_setup_was_read_is_stale_and_does_not_post() {
    let (world, mut h) = job();
    block(&world, &mut h, "Setup2", 15.0);
    let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let mut op = model::operation_of(&world, &e).expect("op");
    BEFORE_8911.set(true);
    op.stamp = crate::operation::current_stamp(&world, &op.tool, &op.src, &op.params, "ProbeWCS1", op.setup.as_deref());
    e.entity_view(&world).set(op);
    let before = status_of(&world, &e);
    BEFORE_8911.set(false);
    assert_eq!(before, OpStatus::Ok, "the version before #8911 takes its own height as current");

    let path = std::env::temp_dir().join(format!("camcraft-8911-{}.camproj", std::process::id()));
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    let loaded = crate::project::load(&back, &path);
    let _ = std::fs::remove_file(&path);
    loaded.expect("load");
    let e = model::find_by_name(&back, "ProbeWCS1").expect("the probe loads");
    let old = model::toolpath_of(&back, &e).expect("the old path is in the file");
    let touch = old.path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!((touch - 20.0).abs() < 1e-6, "the old height: {touch}");
    assert_eq!(status_of(&back, &e), OpStatus::Stale);
    let why = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("the old height is not posted");
    assert!(why.contains("ProbeWCS1: inputs moved since generation"), "{why}");
}

/// A probe path from before #8908 has its clearance at 45, in the block of 50 that
/// stands round the block of its setup. It must not post.
#[test]
fn a_clearance_from_before_the_stock_beside_the_block_was_read_is_stale() {
    let (world, mut h) = job();
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 50.0 }, Default::default()).expect("a high block"));
    let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let stamp_before = |at_fault: bool| {
        BEFORE_8908.set(at_fault);
        let mut op = model::operation_of(&world, &e).expect("op");
        op.stamp = crate::operation::current_stamp(&world, &op.tool, &op.src, &op.params, "ProbeWCS1", op.setup.as_deref());
        e.entity_view(&world).set(op);
        let status = status_of(&world, &e);
        BEFORE_8908.set(false);
        status
    };
    assert_eq!(stamp_before(true), OpStatus::Ok, "the version before #8908 takes its own path as current");
    assert_eq!(status_of(&world, &e), OpStatus::Stale);
    let why = crate::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("the low clearance is not posted");
    assert!(why.contains("ProbeWCS1: inputs moved since generation"), "{why}");
}

/// The same for a stock that Setup2 takes with a cut in it: its middle can be lower
/// than its rim. With no cut, and with no higher block, no stamp moves.
#[test]
fn only_a_probe_whose_clearance_can_rise_moves_its_stamp() {
    let (world, mut h) = job();
    let [before, now] = stamps(&world);
    assert_eq!(before, now, "blocks of one height");
    h.execute(&world, SetSetupStockSource::new(&world, "Setup4", StockSource::FromPrevious).expect("takes the stock"));
    let [before, now] = stamps(&world);
    assert_eq!(before, now, "a carried stock with a cut in it, under the clearance");
    set_clearance(&world, &mut h, 5.0);
    let [before, now] = stamps(&world);
    assert_ne!(before, now, "a carried stock with a cut in it, over the clearance");
    for name in ["Drill1", "Drill3"] {
        h.execute(&world, crate::commands::DeleteOperation::new(&world, name).expect("delete"));
    }
    let [before, now] = stamps(&world);
    assert_eq!(before, now, "a carried stock with no cut");
}

/// The clearance before #8908 is 45 here. A block that ends well under it moves no
/// stamp; one that ends 4 over it, or at it, moves the stamp.
#[test]
fn the_stamp_moves_when_the_block_beside_reaches_the_clearance() {
    for (dz, moves) in [(20.0, false), (25.0, false), (41.0, false), (45.0, true), (49.0, true)] {
        let (world, mut h) = job();
        block(&world, &mut h, "Setup2", dz);
        let [before, now] = stamps(&world);
        assert_eq!(before != now, moves, "a block of {dz}");
    }
    // The clearance of the user counts too.
    let (world, mut h) = job();
    block(&world, &mut h, "Setup2", 49.0);
    set_clearance(&world, &mut h, 53.0);
    let [before, now] = stamps(&world);
    assert_eq!(before, now, "4 over the block");
}

/// Setup1 has a cup (a floor of 20, a rim of 60) and a Drill, Setup2 takes it
/// turned, and Setup3 has an own copy in the hold of Setup2. The probe reads the
/// carried stock, also when its setup does not say so. Its path went to 45 before
/// #8908, in the rim, and that path must not post.
#[test]
fn an_own_copy_on_a_carried_cup_is_stale() {
    let (world, mut h) = (crate::world::new_world(), History::default());
    for name in ["PRB-0400", "DR-0400"] {
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let wall = |x0: f64, y0: f64, x1: f64, y1: f64, z: f64| cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, z)).facets;
    let parts = [wall(-20.0, -20.0, 20.0, 20.0, 20.0), wall(-30.0, -30.0, 30.0, -20.0, 60.0), wall(-30.0, 20.0, 30.0, 30.0, 60.0), wall(-30.0, -20.0, -20.0, 20.0, 60.0), wall(20.0, -20.0, 30.0, 20.0, 60.0)];
    h.execute(&world, ImportModel::from_mesh("cup", crate::geometry::Mesh::from_facets(parts.iter().flat_map(|m| m.iter().copied()).collect())));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "cup".into() }, Default::default()).expect("a cup"));
    let mut hole = drill();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].entry_z, holes[0].floor_z) = (20.0, 18.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    for (from, name, source) in [("Setup1", "Setup2", StockSource::FromPrevious), ("Setup2", "Setup3", StockSource::Own)] {
        h.execute(&world, CreateSetup::new(&world, None, Some(from)).expect("the next setup"));
        if name == "Setup2" {
            h.execute(&world, AlignPartToSetup::angles(&world, name, [0.0, 0.0, 90.0]).expect("turn"));
        }
        if crate::setup_stock::effective(&world, name) != Some(source) {
            h.execute(&world, SetSetupStockSource::new(&world, name, source).expect("the source"));
        }
    }
    assert!(!crate::setup_stock::uses_carried_stock(&world, Some("Setup3")));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup3", Some(1)).expect("G55"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("the probe"));
    set_clearance(&world, &mut h, 1.0);
    for name in ["Drill1", "ProbeWCS1"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generates"));
    }
    let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let start = model::toolpath_of(&world, &e).and_then(|t| t.path.start()).expect("a path").z;
    assert!((start - 85.0).abs() < 1e-6, "25 over the rim: {start}");
    let [before, now] = stamps(&world);
    assert_ne!(before, now, "the path of 45 has another stamp");
    let mut op = model::operation_of(&world, &e).expect("op");
    op.stamp = before;
    e.entity_view(&world).set(op);
    assert_eq!(status_of(&world, &e), OpStatus::Stale);
    let why = crate::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("the low clearance is not posted");
    assert!(why.contains("ProbeWCS1: inputs moved since generation"), "{why}");
}
