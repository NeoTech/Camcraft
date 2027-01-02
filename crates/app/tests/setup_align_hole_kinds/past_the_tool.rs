//! #10170: a cut that takes more than the steel of the tool. A sheet operation can state a kerf that is wider
//! than its head, and the spark of a sinker EDM burns its gap past the electrode, to the side and under the
//! tip. A fixture of another setup in that space asks.
//! Provenance: the cases of the early read of pull request #10402 (the decision of its lead), as our own jobs
//! over the synthetic sinker machine of the sinker suites.
use super::between_cuts::select;
use super::no_proof::{document, stock};
use super::turned_asks::{asks_nothing, each_asks};
use super::turned_jobs::{Row, laser, plasma, posted, waterjet};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::LoadMachine;
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{SinkerBurnOp, SinkerDatum, SinkerPass};
use camcraft_app::schema::ToolDef;
use flecs_ecs::prelude::*;

/// A sheet job with a slim head of 2 mm and this kerf in its operation.
fn with_kerf((world, h): (World, History), width: Option<f64>) -> (World, History) {
    let head = model::find_by_name(&world, "Head").expect("the head");
    let mut def = head.entity_view(&world).try_get::<&ToolDef>(Clone::clone).expect("its sizes");
    def.tool.shank_d = 2.0;
    head.entity_view(&world).set(def);
    let e = model::find_by_name(&world, "Cut").expect("the cut");
    let mut op = model::operation_of(&world, &e).expect("params");
    match &mut op.params {
        OpParams::LaserProfile(p) => p.kerf = width,
        OpParams::PlasmaProfile(p) => p.kerf = width,
        OpParams::WaterjetProfile(p) => p.kerf = width,
        other => panic!("no sheet cut: {other:?}"),
    }
    e.entity_view(&world).set(op);
    (world, h)
}

/// The plate goes to X20 and the sheet to X30. With a kerf of 24 mm the beam goes round at X32 and burns to X44.
const BESIDE: ((f64, f64), (f64, f64), (f64, f64)) = ((45.0, 0.0), (10.0, 10.0), (0.0, 5.0));
const WIDE: Option<f64> = Some(24.0);

#[test]
fn a_kerf_that_is_wider_than_the_head_asks() {
    let (at, size, heights) = BESIDE;
    each_asks(&[
        ("a laser beam", || with_kerf(laser(), WIDE), at, size, heights),
        ("a plasma arc", || with_kerf(plasma(), WIDE), at, size, heights),
        ("a waterjet", || with_kerf(waterjet(), WIDE), at, size, heights),
    ]);
    let none: [Row; 3] = [
        ("a laser beam as wide as its head", || with_kerf(laser(), None), at, size, heights),
        ("a plasma arc as wide as its head", || with_kerf(plasma(), None), at, size, heights),
        ("further out than the kerf", || with_kerf(laser(), WIDE), (60.0, 0.0), size, heights),
    ];
    none.into_iter().for_each(asks_nothing);
    // No post serves a waterjet machine, so only the question is read.
    let (asked, _) = posted(("a waterjet as wide as its head", || with_kerf(waterjet(), None), at, size, heights));
    assert!(asked.is_empty(), "{asked:?}");
}

const MACHINE: &str = include_str!("../edm/sinker-iso-dialect.mch");

/// A burn at the side X20 of a block of 40 x 40 x 20 mm, with a rib of 20 x 1 mm, down to Z`floor`.
fn burn(gap: f64, floor: f64) -> (World, History) {
    let mut text: serde_json::Value = serde_json::from_str(MACHINE).expect("json");
    text["edm"]["conditions"][0]["gap"] = gap.into();
    text["edm"]["conditions"][0]["undersize"] = gap.into();
    let (world, mut h) = document(|w| LoadMachine::new(w, "sinker.mch".into(), Some(parse_mch(&text.to_string()).expect("the machine"))).expect("load"));
    select(&world, &mut h, "Sinker EDM (ISO)");
    stock(&world, &mut h, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, 0.0);
    let mut rib = camcraft_tools::electrode::electrode_tool(20.0, 1.0, 30.0, 15.0);
    rib.shank_d = 6.0;
    h.execute(&world, AddTool::new(&world, "Rib", rib).expect("the electrode"));
    let op = SinkerBurnOp {
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(20.0),
        floor_z: Height::fixed(floor),
        datum: SinkerDatum::WorkTop,
        depth: 20.0 - floor,
        x: 20.0,
        y: 0.0,
        feed: 40.0,
        condition: "S1".into(),
        pass: SinkerPass::Single,
        cavity_x: 0.0,
        cavity_y: 0.0,
        cavity_outline: Vec::new(),
        orbit: None,
        layer: None,
        wear_lost: None,
        wear_over: None,
        picks: Default::default(),
    };
    // No burn goes under the floor of its model, so a low one is in a part that goes out of the stock.
    let src = if floor < 0.0 {
        let part = moved(block(40.0, 40.0, 25.0), Point3::new(0.0, 0.0, 7.5), [0.0, 0.0, 0.0, 1.0]);
        h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part)));
        SrcRef::Entity("part".into())
    } else {
        SrcRef::Stock
    };
    h.execute(&world, CreateOperation::new(&world, "Burn", "Rib", src, OpParams::SinkerBurn(op)).expect("the burn"));
    (world, h)
}

/// The rib goes to X30, and the spark of 0.5 mm to X30.5. The tip stops 0.5 mm over the floor at Z-5.
#[test]
fn the_spark_of_a_sinker_burns_past_the_electrode_and_under_its_tip() {
    let (beside, under) = ((35.2, 0.0), (20.0, 0.0));
    let (size, side, low) = ((10.0, 10.0), (10.0, 20.0), (-14.6, -4.6));
    each_asks(&[
        ("beside the rib", || burn(0.5, 10.0), beside, size, side),
        ("under the tip", || burn(0.5, -5.0), under, size, low),
    ]);
    asks_nothing(("beside the rib, with a small gap", || burn(0.05, 10.0), beside, size, side));
    // That part has no cavity, so the gouge check holds the job: only the question is read.
    let (asked, _) = posted(("under the floor of the burn", || burn(0.5, -5.0), under, size, (-15.1, -5.1)));
    assert!(asked.is_empty(), "{asked:?}");
}
