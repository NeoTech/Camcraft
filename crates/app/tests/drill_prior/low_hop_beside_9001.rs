//! #9001: two holes in front of a block, each before a well that is open at
//! the block's edge. The hole-to-hole rapid rides at Z12 beside the wall that
//! stands between the wells, 18 mm under its top: the tip is outside the
//! stock, and a holder or a wide shank over the edge goes through the wall.
//! Verify must name it and the post must refuse it. A narrow stack, a hop over
//! the stock, a stack clear of the block and a wall that an operation ahead
//! cut down all post.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a 100 x 40 x 30
//! block); no vendor material.
//!
//! Gate map (#9001): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;

/// The stack over the 8 mm flute: (shank diameter, shank length, holder diameter).
type Stack = (f64, f64, f64);
const HOLDER: Stack = (6.0, 4.0, 20.0);
const SHANK: Stack = (12.0, 30.0, 12.0);
const NARROW: Stack = (6.0, 30.0, 6.0);

/// The two wells, and the wall between them.
const WELLS: [(&str, f64, f64); 2] = [("Slot1", -30.0, 26.0), ("Slot2", 30.0, 26.0)];
const WALL: (&str, f64, f64) = ("Slot3", 0.0, 40.0);

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

/// A channel along Y at `x`, from Y 0 out over the edge at Y 20, down to Z 10.
fn slot(x: f64, width: f64) -> OpParams {
    OpParams::Slot {
        links: camcraft_app::links::Links::PLANAR,
        a: Point2::new(x, 0.0),
        b: Point2::new(x, 20.0),
        width,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: None,
        top_z: Height::fixed(30.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 4.0,
        stepover: 2.4,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

fn drill(y: f64, hop: f64, radius: f64) -> OpParams {
    let hole = |x: f64| Hole { xy: Point2::new(x, y), radius, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false };
    OpParams::Drill {
        clearance_z: Height::fixed(55.0),
        retract_z: Some(Height::fixed(hop)),
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![hole(-30.0), hole(30.0)],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

/// A disc of radius 6 over the place of the wall, that hops from level to level at Z 12.
fn disc() -> OpParams {
    OpParams::Circular {
        pass_start: Default::default(),
        links: camcraft_app::links::Links { level: camcraft_app::links::Link::Retract, ..camcraft_app::links::Links::PLANAR },
        center: Point2::new(0.0, 14.0),
        radius: 6.0,
        vault: false,
        stepover: 1.5,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(55.0),
        retract_z: Some(Height::fixed(12.0)),
        top_z: Height::fixed(11.0),
        bottom_z: Height::fixed(8.0),
        stepdown: 1.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        tilt: None,
        picks: Default::default(),
    }
}

/// One job: the block's X length, the slots ahead of the drill, the cutter
/// diameter of the drill and of the mill ahead, the drill's stack, the holes'
/// Y and the hop's height.
struct Job<'a> {
    dx: f64,
    ahead: &'a [(&'static str, f64, f64)],
    cutter: f64,
    stack: Stack,
    y: f64,
    hop: f64,
}

/// The findings of the drill, its hole-to-hole rapid, and what the post says.
fn run(job: &Job) -> (Vec<Warning>, usize, Result<(), String>) {
    let (shank_d, shank_len, holder_d) = job.stack;
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: job.dx, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let shaped = Tool { diameter: job.cutter, flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("DR-0600") };
    let mill = if job.cutter > 6.0 { "EM-1200-2FL" } else { "EM-0600-4FL" };
    for (name, tool) in [("Mill", catalog_tool(mill)), ("Drill", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let half = job.dx / 2.0;
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-half, -20.0, 0.0), Point3::new(half, 20.0, 6.0))));
    let mut add = |name: &str, tool: &str, src: SrcRef, params: OpParams| {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    for &(name, x, width) in job.ahead {
        add(name, "Mill", SrcRef::Stock, slot(x, width));
    }
    add("Drill1", "Drill", SrcRef::Entity("part".into()), drill(job.y, job.hop, job.cutter / 2.0));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    let m = &tp.path.moves[link];
    assert_eq!(m.from.z.min(m.to.z), job.hop, "the hop rides at Retract");
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

fn refused(what: &str, job: &Job) {
    let (warns, link, posted) = run(job);
    assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }], "{what}");
    let refusal = posted.expect_err(what);
    assert!(refusal.contains(&format!("shank/holder at move {link}")), "{what}: {refusal}");
}

fn posts(what: &str, job: &Job) {
    let (warns, _, posted) = run(job);
    assert_eq!(warns, vec![], "{what}");
    assert!(posted.is_ok(), "{what}: {posted:?}");
}

/// The issue's job: both wells ahead, a 6 mm drill.
fn issue(stack: Stack, y: f64, hop: f64) -> Job<'static> {
    Job { dx: 100.0, ahead: &WELLS, cutter: 6.0, stack, y, hop }
}

#[test]
fn a_holder_or_a_shank_over_the_edge_of_the_block_holds_the_post() {
    for (name, stack) in [("holder", HOLDER), ("shank", SHANK)] {
        for y in [23.1, 24.0] {
            refused(&format!("{name} at Y{y}"), &issue(stack, y, 12.0));
        }
    }
}

#[test]
fn a_hop_that_clears_the_block_posts() {
    for (name, stack) in [("holder", HOLDER), ("shank", SHANK)] {
        posts(&format!("{name} over the stock"), &issue(stack, 24.0, 31.0));
        posts(&format!("{name} clear of the block"), &issue(stack, 30.5, 12.0));
    }
    posts("a narrow stack beside the block", &issue(NARROW, 24.0, 12.0));
}

/// With nothing ahead there is no grid of the program ahead: the raw stock's
/// own solid answers.
#[test]
fn a_holder_beside_a_raw_block_holds_the_post() {
    refused("raw block", &Job { dx: 34.0, ahead: &[], ..issue(HOLDER, 24.0, 12.0) });
    posts("raw block, clear", &Job { dx: 34.0, ahead: &[], ..issue(HOLDER, 30.5, 12.0) });
}

#[test]
fn a_wall_that_an_operation_ahead_cut_down_is_air_for_the_holder() {
    posts("wall cut down", &Job { ahead: &[WELLS[0], WELLS[1], WALL], ..issue(HOLDER, 24.0, 12.0) });
}

/// The law reads each kind of operation, not the drill alone: a disc over the
/// wall that was cut down hops under the raw stock's top, and posts.
#[test]
fn a_low_hop_of_another_kind_over_the_cut_wall_posts() {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let (shank_d, shank_len, holder_d) = HOLDER;
    let mill = catalog_tool("EM-0600-4FL");
    let short = Tool { flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..mill.clone() };
    for (name, tool) in [("Mill", mill), ("Short", short)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let cuts = [WELLS[0], WELLS[1], WALL].map(|(name, x, width)| (name, "Mill", slot(x, width)));
    for (name, tool, params) in cuts.into_iter().chain([("Disc", "Short", disc())]) {
        history.execute(&world, CreateOperation::new(&world, name, tool, SrcRef::Stock, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    }
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Disc").expect("op")).expect("path");
    let low = |m: &camcraft_app::cl::Move| {
        m.kind == MoveKind::Rapid && m.from.z.min(m.to.z) <= 12.0 && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 0.1
    };
    assert!(tp.path.moves.iter().any(low), "the levels hop at Retract");
    assert_eq!(tp.warnings, vec![]);
    let posted = posting::post_setup_unwritten(&world).map(|_| ());
    assert!(posted.is_ok(), "{posted:?}");
}

/// A setup that carries a 10 mm block and declares a 30 mm one is judged
/// against the higher of the two: the wall between its own two wells stands to
/// the declared top, although the carried block ends at Z 10.
#[test]
fn a_wall_of_a_block_declared_over_the_carried_stock_holds_the_post() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
    use camcraft_app::setup_stock::StockSource;
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let block = |dz: f64| StockShape::Box { dx: 100.0, dy: 40.0, dz };
    history.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    history.execute(&world, SetStock::new(&world, block(10.0), Default::default()).expect("stock"));
    history.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    history.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    history.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    history.execute(&world, SetStock::new(&world, block(30.0), Default::default()).expect("declared"));
    let (shank_d, shank_len, holder_d) = HOLDER;
    let shaped = Tool { diameter: 6.0, flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("DR-0600") };
    for (name, tool) in [("Mill", catalog_tool("EM-0600-4FL")), ("Drill", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
    let ops = WELLS.map(|(name, x, width)| (name, "Mill", SrcRef::Stock, slot(x, width)));
    for (name, tool, src, params) in ops.into_iter().chain([("Drill1", "Drill", SrcRef::Entity("part".into()), drill(24.0, 12.0, 3.0))]) {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    }
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    let hit = Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 };
    assert!(tp.warnings.contains(&hit), "{:?} {:?}", tp.warnings, tp.path.notes);
}

/// A coarse grid of the program ahead does not reach out over the block's
/// edge: 0.5 mm of air beside it is air.
#[test]
fn a_holder_half_a_millimetre_clear_of_the_block_posts_with_large_tools() {
    posts("12 mm tools", &Job { cutter: 12.0, stack: (12.0, 4.0, 20.0), ..issue(HOLDER, 30.5, 12.0) });
}
