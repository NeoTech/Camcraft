//! #8946: a program that posts with the links on the retract plane also
//! posts with the links over the carried stock. Three programs that the
//! first version of the change lost: one that it refused (the entry of a
//! level link, planned from the raised plane, crossed an earlier cut), one
//! whose first entry it changed (an arc became an axial dive into the
//! stock), and one over stock that a Face lowered.
//!
//! Provenance: our own outlines; the first is from the review of the first
//! version of this change. No vendor material.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, SetStock};
use camcraft_app::links::Link;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-0400-2FL";
const TOP: f64 = 14.0;
const CLEARANCE: f64 = 26.0;

/// `outline` in a 60 x 50 block to `stock`, with the tool of this file
/// (`center_cutting` as asked), and a Face down to `faced` ahead.
fn world(outline: &[(f64, f64)], stock: f64, center_cutting: bool, faced: Option<f64>) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 50.0, dz: stock }, Default::default()).expect("stock"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    tool.center_cutting = center_cutting;
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let corners: String = outline.iter().map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).collect();
    let dxf = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nu\n90\n{}\n70\n1\n{corners}0\nENDSEC\n0\nEOF\n",
        outline.len()
    );
    h.execute(&world, ImportDxf::from_bytes(&world, None, "u.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("dxf"));
    if let Some(z) = faced {
        let mut f = seed_params(OpType::Face.ordinal());
        let OpParams::Face { cut_z, clearance_z, .. } = &mut f else { unreachable!("a Face") };
        (*cut_z, *clearance_z) = (Height::fixed(z), Height::fixed(45.0));
        h.execute(&world, CreateOperation::new(&world, "F", TOOL, SrcRef::Stock, f).expect("face"));
        h.execute(&world, GenerateOperation::new(&world, "F").expect("generate the face"));
    }
    (world, h)
}

/// What one case asks of the seed of its kind.
struct Ask {
    retract: f64,
    stepover: f64,
    stepdown: f64,
    height: f64,
    links: (Link, Link),
    entry: (Entry3D, Option<Entry3D>),
    blend: bool,
}

fn op(kind: OpType, a: &Ask) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    let (OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, blend_turns, .. }
    | OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, links, blend_turns, .. }) = &mut p
    else {
        unreachable!("a 2D Pocket or a 2D Offset")
    };
    (*clearance_z, *retract_z) = (Height::fixed(CLEARANCE), Some(Height::fixed(a.retract)));
    (*top_z, *bottom_z) = (Height::fixed(TOP), Height::fixed(7.0));
    (*stepdown, *stepover, *entry, *blend_turns) = (a.stepdown, a.stepover, a.entry.0, a.blend);
    (links.level, links.pass, links.transition, links.approach.plunge_height) = (a.links.0, a.links.1, a.entry.1, a.height);
    p
}

/// Generate `p` as P1 and post: the path, and the rapid law's and the
/// post's complaints.
fn run(world: &World, h: &mut History, p: OpParams) -> (Toolpath, Vec<String>) {
    let layer = SrcRef::Selection(vec![GeoSel { entity: "u".into(), feature: FeatureSel::SketchLayer("u".into()) }]);
    h.execute(world, CreateOperation::new(world, "P1", TOOL, layer, p).expect("create"));
    h.execute(world, GenerateOperation::new(world, "P1").unwrap_or_else(|e| panic!("the operation is refused: {e}")));
    let e = model::find_by_name(world, "P1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("the operation has a path");
    let mut wrong: Vec<String> = tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).map(ToString::to_string).collect();
    if let Err(why) = posting::post_setup_unwritten(world) {
        wrong.push(why);
    }
    (tp.path.clone(), wrong)
}

/// The lowest rapid of `path` with a run in XY.
fn lowest_link(path: &Toolpath) -> f64 {
    let sideways = |m: &&camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.from.x != m.to.x || m.from.y != m.to.y);
    path.moves.iter().filter(sideways).map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min)
}

/// The quadrilateral of the review, with a tool that is not centre-cutting
/// and a Ramp entry: it posts with the links on the retract plane, so it
/// posts with them over the stock. Planned from the raised plane, the ramp
/// of a level link crossed an earlier cut and the operation was refused.
#[test]
fn a_pocket_that_posts_from_the_retract_plane_is_not_refused_over_carried_stock() {
    let outline = [(1.183, -14.229), (7.591, 12.093), (-1.183, 14.229), (-7.591, -12.093)];
    let ask = Ask {
        retract: 15.0,
        stepover: 2.2,
        stepdown: 1.0,
        height: 5.0,
        links: (Link::KeepDown, Link::Clearance),
        entry: (Entry3D::Ramp, Some(Entry3D::Plunge)),
        blend: false,
    };
    let (world, mut h) = world(&outline, 16.5, false, None);
    let mut p = op(OpType::Pocket, &ask);
    let OpParams::Pocket { strategy, .. } = &mut p else { unreachable!("a 2D Pocket") };
    *strategy = PocketStrategy::OffsetRings;
    let (path, wrong) = run(&world, &mut h, p);
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(lowest_link(&path) >= 16.5 - 1e-9, "a link crosses at Z {:.3}, in the stock", lowest_link(&path));
}

/// A 2D Offset in one level with an Arc entry from the plunge height over
/// the Top, which is over the stock: no entry rapids into the stock, so
/// the generator is not given the carried top. The first entry is that arc,
/// as with the links on the retract plane, and not a start from over the
/// stock. Only the links rise: to the plunge height over the stock, and
/// never over the clearance plane. From a link the tool comes down by a
/// feed.
#[test]
fn a_link_under_the_stock_leaves_the_first_entry_as_it_was() {
    let outline = [(-25.0, -20.0), (25.0, -20.0), (25.0, 20.0), (-25.0, 20.0)];
    for (height, start_y, plane) in [(5.0, -6.8, 20.5), (12.0, -13.8, CLEARANCE)] {
        let ask = Ask { retract: 14.5, stepover: 1.8, stepdown: 7.0, height, links: (Link::Retract, Link::Retract), entry: (Entry3D::Arc, None), blend: false };
        let (world, mut h) = world(&outline, 15.5, true, None);
        let (path, wrong) = run(&world, &mut h, op(OpType::Offset2D, &ask));
        assert!(wrong.is_empty(), "{wrong:?}");
        assert!(!path.notes.iter().any(|n| n.starts_with("entry") || n.starts_with(camcraft_app::operation::CARRIED_STOCK_NOTE)), "{:?}", path.notes);
        let first = path.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("a cut");
        let (from, to) = ((first.from.x, first.from.y, first.from.z), (first.to.x, first.to.y, first.to.z));
        assert_eq!((from, to), ((6.8, start_y, TOP + height), (6.8, -1.8, TOP)), "the first entry moved");
        assert_eq!(lowest_link(&path), plane, "the links cross at the plunge height over the stock");
        let highest = path.moves.iter().map(|m| m.from.z.max(m.to.z)).fold(f64::MIN, f64::max);
        assert_eq!(highest, CLEARANCE, "a move goes over the clearance plane");
        let rapid_down = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z && m.to.z < 15.5).count();
        assert_eq!(rapid_down, 0, "the tool comes down from a link by a rapid where stock stood before the operation");
    }
}

/// A 2D Offset under a Face that lowered the stock from 17 to 16, with the
/// retract plane under both, a plunge height of 0.3 and blended turns. With
/// the links on the retract plane it posts. The first version of the
/// change left one rapid that the rapid law read against the uncut block,
/// and the post was held.
#[test]
fn a_2d_offset_over_faced_stock_posts() {
    let outline = [(-20.0, -15.0), (20.0, -15.0), (20.0, 1.0), (3.0, 1.0), (3.0, 15.0), (-20.0, 15.0)];
    let ask = Ask { retract: 14.2, stepover: 1.168, stepdown: 6.0, height: 0.3, links: (Link::Retract, Link::KeepDown), entry: (Entry3D::Ramp, Some(Entry3D::Plunge)), blend: true };
    let (world, mut h) = world(&outline, 17.0, true, Some(16.0));
    let (_, wrong) = run(&world, &mut h, op(OpType::Offset2D, &ask));
    assert!(wrong.is_empty(), "{wrong:?}");
}
