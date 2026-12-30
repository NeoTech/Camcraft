//! #3371: each reader of the stock that a form mill leaves takes the inner
//! bound, and the wall refinement of the gouge verdict takes the outline.
//! Provenance: our own blocks, our own numbers.

use super::*;
use crate::commands::{
    ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupProbeWorkOffset,
    SetSetupStockSource, SetSetupWorkOffset, SetStock,
};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::operation::{Height, HeightReference, OpParams, SrcRef};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;
use crate::stock_sim::{FORM_PILOT_REFUSAL, TiltRead};
use flecs_ecs::prelude::{Entity, World};

/// Setup1 with a roundover (radius 3 over a 2 mm face, and a pilot of
/// `pilot_len`) that climbs through a block of 20, then Setup2 with a setup
/// probe on the stock `source`. The entity is the operation, "Drill1": no
/// operation cuts with a form mill yet (#3375), so a drill takes the bit and
/// the ramp after it generates.
pub(crate) fn job(source: StockSource, pilot_len: f64) -> (World, Entity) {
    use camcraft_tools::form_mill::{FormPreset, FormSpec};
    let (world, mut h) = (crate::world::new_world(), History::default());
    let cat = |name: &str| crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    for name in ["PRB-0400", "DR-0400"] {
        h.execute(&world, AddTool::new(&world, name, cat(name)).expect("tool"));
    }
    let block = |h: &mut History, setup: &str| {
        h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("a block"));
    };
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    block(&mut h, "Setup1");
    let above = |dz| Height::of(HeightReference::TopOfStock, dz);
    let hole = Hole { xy: Point2::new(-15.0, 0.0), radius: 2.0, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false };
    let drill = OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: above(10.0), retract_z: Some(above(4.0)),
        top_z: above(0.0), bottom_z: None, cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 180.0, plunge_feed: 180.0,
        holes: vec![hole], cross: Vec::new(), picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, drill).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if crate::setup_stock::effective(&world, "Setup2") != Some(source) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("the stock source"));
    }
    if source == StockSource::Own {
        block(&mut h, "Setup2");
    }
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("G55"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));

    let round = FormPreset::Roundover { radius: 3.0, pilot_radius: 2.0, height: 8.0 + pilot_len };
    let mut tool = Tool { kind: ToolKind::FormMill, tip_angle: 0.0, corner_r: 0.0, tip_diameter: 0.0, ..cat("DR-0600") };
    tool.form = Some(FormSpec::from_preset(round, pilot_len).expect("a preset"));
    tool.settle_form();
    let bit = crate::model::find_by_name(&world, "DR-0400").expect("the tool");
    bit.entity_view(&world).set(crate::schema::ToolDef { tool, number: Some(1) });
    let e = crate::model::find_by_name(&world, "Drill1").expect("the drill");
    let ramp = crate::cl::Move::new(crate::cl::MoveKind::Feed, Point3::new(-15.0, 0.0, 12.0), Point3::new(15.0, 0.0, 18.0), Some(300.0));
    e.entity_view(&world).set(crate::schema::Toolpath::new(crate::cl::Toolpath::new(vec![ramp]), Vec::new()));
    // The new bit and path are the current ones.
    let mut op = crate::model::operation_of(&world, &e).expect("the operation");
    op.stamp = crate::operation::current_stamp(&world, &op.tool, &op.src, &op.params, "Drill1", op.setup.as_deref());
    e.entity_view(&world).set(op);
    (world, e)
}

/// The inner bound refuses a pilot by name and the outer bound cuts it, so
/// the refusal says which one a reader took. `rest::carried_placed_body` and
/// `operation::standing_way` have their own tests, and the rest chain gives a
/// piloted bit no cut, so `standing_stock` is read by its columns below.
#[test]
fn each_reader_of_the_stock_left_takes_the_inner_bound() {
    let said = |what: &str, why: Option<String>| {
        let why = why.unwrap_or_else(|| panic!("{what}: cut with the outer bound"));
        assert!(why.contains(FORM_PILOT_REFUSAL), "{what}: {why}");
    };
    let read = |pilot_len: f64| {
        let (world, e) = job(StockSource::FromPrevious, pilot_len);
        // The program's own plan refuses a drill with a form mill (#3375 opens
        // the operations), so the plan of the operation goes in its place.
        let planned = crate::stock_sim::plan_ops(&world, &[("Drill1".to_owned(), e)]).expect("a plan");
        let planned = left_of(&world, planned);
        let incoming = crate::stock_sim::carry::walk(&world, &planned, Vec::new(), (Some("Setup2"), TiltRead::Exact), false, f64::INFINITY).map(|_| ());
        let held = crate::held_stock::rough(&world, Some("Setup2")).map(|h| assert!(h.is_some(), "Setup2 takes over a stock"));
        [("plan_left_standing", incoming), ("held_stock::rough", held)]
    };
    for (what, got) in read(0.0) {
        got.unwrap_or_else(|why| panic!("{what}: {why}"));
    }
    for (what, got) in read(1.0) {
        said(what, got.err());
    }
}

#[test]
fn the_stock_behind_a_clip_is_the_inner_bound() {
    let (world, e) = job(StockSource::Own, 0.0);
    let read = crate::rest::standing_stock(&world, "ProbeWCS1", Some("Setup2"), 2.0, TiltRead::Exact)
        .unwrap_or_else(|e| panic!("{e}"))
        .expect("a cut stands behind the clip");
    let swept = |inner: bool| {
        let mut planned = crate::stock_sim::plan_ops(&world, &[("Drill1".to_owned(), e)]).expect("a plan");
        if inner {
            left_standing(&mut planned);
        }
        let walked = crate::stock_sim::carry::walk(&world, &planned, Vec::new(), (Some("Setup2"), TiltRead::Exact), false, 2.0);
        walked.unwrap_or_else(|e| panic!("{e}")).held.into_tops().expect("tops")
    };
    let (inner, outer) = (swept(true), swept(false));
    assert_eq!((read.nx, read.ny), (inner.nx, inner.ny));
    let mut apart = 0;
    for k in 0..read.nx * read.ny {
        assert!((read.top_at(k) - inner.top_at(k)).abs() < 1e-12, "column {k}: {} vs {}", read.top_at(k), inner.top_at(k));
        apart += usize::from(inner.top_at(k) > outer.top_at(k) + 1e-6);
    }
    assert!(apart > 10, "the bounds are apart on {apart} columns");
}
