//! #8908: the law of the first rapid decides if the setup probe is raised. Where
//! that law does not hold the path at the clearance of the user, the path and the
//! program are the ones that the user asked for, also where another reading of the
//! stock finds more: a block that a model as wide took down, and the ridge of a
//! tilted block between the cells of the simulation.
//! Gate map: covers app::operation::setup_probe_aim and app::commands::setup_probe.
//! Provenance: our own blocks, our own numbers; the two documents are the ones of
//! our pre-review of the fifth version.

use super::*;
use camcraft_app::commands::{AddTool, TagFixture};

#[path = "probe_clearance_copies.rs"]
mod copies;
#[path = "probe_clearance_way_down.rs"]
mod way_down;

/// Setup1 (a block of 20, a Face), Setup2 in a new hold with a block of 80 x 80 x
/// 311 and no operation, Setup3 in that hold with a stock from a model that is as
/// wide, 80 x 80 x 14, and the probe. On the machine whose Z slide is 336.55 long.
fn a_model_as_wide_as_the_block_before_it(width: f64) -> (World, History) {
    let (world, mut h) = behind_an_empty_setup([80.0, 80.0, 311.0], [80.0, 80.0, 14.0]);
    let half = width * 0.5;
    model_block(&world, &mut h, "Setup3", "blank", cube(Point3::new(-half, -half, 0.0), Point3::new(half, half, 14.0)));
    low_ceiling(&world, &mut h);
    (world, h)
}

/// A short drill in the active setup, from Z14 down to Z3, beside the model.
fn a_deep_drill(world: &World, h: &mut History, over: f64) {
    let mut short = catalog_tool("DR-0400");
    short.holder_len = 5.0;
    h.execute(world, AddTool::new(world, "DR-SHORT", short).expect("a short drill"));
    let mut hole = one_hole();
    if let OpParams::Drill { holes, clearance_z, .. } = &mut hole {
        (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(60.0, 0.0), 14.0, 3.0);
        *clearance_z = Height::fixed(over);
    }
    h.execute(world, CreateOperation::new(world, "Drill3", "DR-SHORT", SrcRef::Stock, hole).expect("drill"));
    h.execute(world, GenerateOperation::new(world, "Drill3").expect("generates"));
}

/// The first loss of the pre-review. A model that is as wide as the block before
/// it takes that block down (#8911), so the law reads no stock of 311 and does not
/// hold a clearance of 100. The probe stays at 100, generated before the drill
/// after it, and the program posts from 100. With the default clearance it starts
/// 25 over its own stock.
#[test]
fn a_model_as_wide_as_the_block_before_it_leaves_the_clearance_of_the_user() {
    let (world, mut h) = a_model_as_wide_as_the_block_before_it(80.0);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 39.0)), "the default: 25 over its own stock");
    clearance(&world, &mut h, 100.0);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 100.0)), "the probe, generated before the drill");
    h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate"));
    a_deep_drill(&world, &mut h, 100.0);
    let way = post_of(&world).map(|_| posted_way(&world)[1].clone());
    assert_eq!(way, Ok("G00 G43 H01 Z100.".to_owned()));
}

/// The control: round a model that is narrower, the block of 311 stands, and the
/// law holds a clearance of 100 under it. The probe goes 25 over the block.
#[test]
fn a_model_that_is_narrower_than_the_block_before_it_is_under_that_block() {
    let (world, mut h) = a_model_as_wide_as_the_block_before_it(30.0);
    clearance(&world, &mut h, 100.0);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 336.0)));
}

/// The second loss of the pre-review: a block that is carried and tilted by 8
/// degrees, and after it a setup in the same hold with a block of 14 and the
/// probe. The ridge of the tilted block is between the cells of the simulation. The law reads a top, and the probe is
/// raised under that top and on it, and not a step over it: there the path is the
/// one of the user, and the program posts.
#[test]
fn over_the_top_that_the_law_reads_of_a_tilted_block_the_clearance_stays() {
    let (world, mut h) = two(None, StockSource::FromPrevious);
    off(&world, &mut h);
    block(&world, &mut h, "Setup1", [60.0, 160.0, 60.0]);
    add_tool(&world, &mut h, "DR-0400");
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].entry_z, holes[0].floor_z) = (60.0, 58.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    h.execute(&world, ImportModel::from_mesh("part", small_model(5.0)));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [8.0, 0.0, 0.0]).expect("tilt"));
    pick(&world, &mut h, "Setup2", StockSource::FromPrevious);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::Own));
    block(&world, &mut h, "Setup3", [40.0, 40.0, 14.0]);
    probe_in(&world, &mut h, "Setup3", 2);
    clearance(&world, &mut h, 5.0);
    let (touch, raised) = path_of(&world, &mut h).expect("the probe");
    // The top that the law reads: the probe went 25 over it.
    let top = raised - OVER;
    assert!(top > touch + 1.0, "the ridge is over the touch: {top}, {touch}");
    for (z, goes) in [(top - 0.02, raised), (top, raised), (top + 0.004, top + 0.004), (top + 0.02, top + 0.02)] {
        clearance(&world, &mut h, z);
        let got = path_of(&world, &mut h).expect("the probe").1;
        assert!((got - goes).abs() < 1e-9, "top {top}, clearance {z}: {got}, not {goes}");
    }
    post_of(&world).expect("a start over the top that the law reads posts");
}

/// Steel is not stock. A fixture that is higher than the clearance holds the first
/// rapid too, but the probe is raised only over stock: the path stays, and the post
/// refuses it for the fixture, as before.
#[test]
fn a_fixture_over_the_clearance_does_not_raise_the_probe() {
    let (world, mut h) = same_hold([80.0, 80.0, 15.5], Some(15.0), [60.0, 90.0, 15.0]);
    h.execute(&world, ImportModel::from_mesh("clamp", cube(Point3::new(60.0, -10.0, 0.0), Point3::new(80.0, 10.0, 60.0))));
    h.execute(&world, TagFixture::new(&world, "clamp", Some("Setup2")).expect("a fixture"));
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 40.0)), "25 over its own block, under the fixture of 60");
    let why = post_of(&world).expect_err("the first rapid is under the fixture");
    assert!(why.contains("ProbeWCS1: the first rapid") && why.contains("Z60.000"), "{why}");
}
