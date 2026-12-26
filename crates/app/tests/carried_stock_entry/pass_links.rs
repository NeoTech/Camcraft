//! #8946: a 2D Pocket, a 2D Offset and a 2D Adaptive over stock that stands
//! over the retract plane. The links between the passes cross over that
//! stock, so the rapid law convicts none of them and the program posts.
//! The first case is the one that was measured on the issue: with Zigzag
//! and the pass link Retract the post held each program.
//!
//! Provenance: our own rectangle and stock. No vendor material.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, SetStock,
};
use camcraft_app::links::Link;
use camcraft_app::machining2d::{AdaptiveMethod, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{CARRIED_STOCK_NOTE, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-0600-4FL";
/// The top of the stock, 2 mm over the retract plane and 3 mm over the Top.
const STOCK: f64 = 10.0;
const RETRACT: f64 = 8.0;
const TOP: f64 = 7.0;
const CLEARANCE: f64 = 20.0;

/// A `w` x `h` rectangle about the origin in a 40 x 40 stock to `stock`.
fn world(w: f64, h: f64, stock: f64) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut hist = History::default();
    let shape = StockShape::Box { dx: 40.0, dy: 40.0, dz: stock };
    hist.execute(&world, SetStock::new(&world, shape, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    hist.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let (x, y) = (w / 2.0, h / 2.0);
    let corners: String = [(-x, -y), (x, -y), (x, y), (-x, y)].iter().map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).collect();
    let dxf = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nr\n90\n4\n70\n1\n{corners}0\nENDSEC\n0\nEOF\n"
    );
    hist.execute(&world, ImportDxf::from_bytes(&world, None, "r.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("dxf"));
    (world, hist)
}

/// `kind` with its seed's settings and the heights and links of this file.
fn op(kind: OpType, link: Link, ask: Entry3D, height: f64) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    let (OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, helix_radius, .. }
    | OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, helix_radius, .. }
    | OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, helix_radius, .. }) = &mut p
    else {
        unreachable!("a kind of the 2D Pocket family")
    };
    (*clearance_z, *retract_z) = (Height::fixed(CLEARANCE), Some(Height::fixed(RETRACT)));
    (*top_z, *bottom_z) = (Height::fixed(TOP), Height::fixed(1.0));
    (*stepdown, *stepover, *helix_radius, *entry) = (3.0, 2.4, 1.0, ask);
    (links.level, links.pass) = (link, link);
    links.approach.plunge_height = height;
    if let OpParams::Pocket { strategy, .. } = &mut p {
        *strategy = PocketStrategy::Zigzag;
    }
    if let OpParams::Adaptive2D { method, .. } = &mut p {
        *method = AdaptiveMethod::Trochoidal;
    }
    p
}

/// Generate `p`: the lowest traverse, and what is wrong with the program.
fn run(world: &World, h: &mut History, p: OpParams) -> (f64, Vec<String>) {
    let layer = SrcRef::Selection(vec![GeoSel { entity: "r".into(), feature: FeatureSel::SketchLayer("r".into()) }]);
    h.execute(world, CreateOperation::new(world, "P1", TOOL, layer, p).expect("create"));
    h.execute(world, GenerateOperation::new(world, "P1").expect("generate"));
    let e = model::find_by_name(world, "P1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    let mut wrong: Vec<String> =
        tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).map(ToString::to_string).collect();
    if let Err(why) = posting::post_setup_unwritten(world) {
        wrong.push(why);
    }
    let low = tp
        .path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y))
        .map(|m| m.from.z.min(m.to.z))
        .fold(f64::INFINITY, f64::min);
    let carried = tp.path.notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE));
    // Where the entry reads the carried top, the links are over it. Where only
    // a link crossed under the stock, the entry is as before and nothing is said.
    assert!(!carried || low >= STOCK, "the carried top is said and a link is under it: {:?}", tp.path.notes);
    (low, wrong)
}

/// Each link and entry of `kind` posts over the carried stock, and no
/// traverse is under its top.
fn assert_posts(kind: OpType, height: f64) {
    for (w, d) in [(17.29, 9.16), (24.0, 16.0)] {
        for link in [Link::Retract, Link::KeepDown] {
            for ask in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
                let (world, mut h) = world(w, d, STOCK);
                let (low, wrong) = run(&world, &mut h, op(kind, link, ask, height));
                assert!(low >= STOCK - 1e-9, "{kind:?} {w} x {d}, {link:?}, {ask:?}: a traverse at Z {low:.3} is in the stock");
                assert!(wrong.is_empty(), "{kind:?} {w} x {d}, {link:?}, {ask:?}: {wrong:?}");
            }
        }
    }
}

#[test]
fn a_zigzag_pocket_over_carried_stock_posts() {
    assert_posts(OpType::Pocket, 2.0);
}

#[test]
fn a_2d_offset_over_carried_stock_posts() {
    assert_posts(OpType::Offset2D, 2.0);
}

#[test]
fn a_trochoidal_adaptive_over_carried_stock_posts() {
    assert_posts(OpType::Adaptive2D, 2.0);
}

/// With a plunge height of zero each dive feeds from the plane that it is
/// on: no rapid goes down into the stock. The traverse asks for the
/// carried top then.
#[test]
fn a_pocket_that_feeds_each_dive_reads_the_carried_stock_too() {
    assert_posts(OpType::Pocket, 0.0);
    assert_posts(OpType::Offset2D, 0.0);
}

/// With no stock over the Top the links stay on the retract plane.
#[test]
fn a_pocket_with_no_carried_stock_keeps_the_retract_plane() {
    let (world, mut h) = world(17.29, 9.16, TOP);
    let (low, wrong) = run(&world, &mut h, op(OpType::Pocket, Link::Retract, Entry3D::Plunge, 2.0));
    assert!((low - RETRACT).abs() < 1e-9, "the lowest traverse is at Z {low:.3}, not on the retract plane");
    assert!(wrong.is_empty(), "{wrong:?}");
}
