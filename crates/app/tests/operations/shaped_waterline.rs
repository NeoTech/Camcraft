//! 3D Finish Waterline with a flat end mill and a bull-nose (#1531),
//! over the command surface: a filleted step plans at the stated
//! stepdown and verifies with no gouge (the rest is reported unmeasured,
//! which holds the post), and every other pattern refuses those tools by
//! name, saying which pattern cuts with them.
//!
//! Provenance: our own synthetic part (a step with a concave fillet,
//! extruded); no vendor material consulted.
//!
//! Gate map (M4.4): covers app::operation (finish3d_tool, finish3d_shaped,
//! the 3D Finish arm), motion::finishing3d (shaped_waterline) and
//! sim::verify (law (f) with a flat or bull-nose cutter).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The part's section in XZ, counter-clockwise: a floor at z 4 for
/// x 0..10, an R3 concave fillet to a wall at x 13, and a top at z 12.
/// `n` chords on the fillet. Every point sees (20, 0), the first one.
fn section(n: usize) -> Vec<(f64, f64)> {
    let mut s = vec![(20.0, 0.0), (20.0, 12.0), (13.0, 12.0)];
    for i in 0..=n {
        let t = std::f64::consts::FRAC_PI_2 * (i as f64) / (n as f64);
        s.push((10.0 + 3.0 * t.cos(), 7.0 - 3.0 * t.sin()));
    }
    s.extend([(0.0, 4.0), (0.0, 0.0)]);
    s
}

/// The section extruded along Y from 0 to 20: one closed solid.
fn step_facets() -> Vec<Triangle> {
    let poly = section(6);
    let (y0, y1) = (0.0, 20.0);
    let m = poly.len();
    let mut tris = Vec::new();
    let (x0, z0) = poly[0];
    for i in 1..(m - 1) {
        let (xa, za) = poly[i];
        let (xb, zb) = poly[i + 1];
        tris.push(Triangle::new(p3(x0, y0, z0), p3(xa, y0, za), p3(xb, y0, zb)));
        tris.push(Triangle::new(p3(x0, y1, z0), p3(xb, y1, zb), p3(xa, y1, za)));
    }
    for i in 0..m {
        let (ax, az) = poly[i];
        let (bx, bz) = poly[(i + 1) % m];
        tris.push(Triangle::new(p3(ax, y0, az), p3(ax, y1, az), p3(bx, y1, bz)));
        tris.push(Triangle::new(p3(ax, y0, az), p3(bx, y1, bz), p3(bx, y0, bz)));
    }
    tris
}

fn finish(pattern: FinishPattern, stepdown: Option<f64>) -> OpParams {
    OpParams::Finish3D {
        pattern,
        direction_angle: 0.0,
        pass_start: Default::default(),
        stepover: None,
        tolerance: 0.01,
        chord_tolerance: None,
        clearance_z: Height::fixed(20.0),
        retract_z: None,
        top_z: Height::fixed(11.0),
        bottom_z: Height::fixed(4.0),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        fill_openings: None,
        gap_link: GapLink::Jump,
        waterlines: true,
        stepdown,
        picks: Default::default(),
    }
}

/// The step, its bounding stock, the named catalog tool and a setup.
fn world_with(tool: &str) -> (World, History) {
    let world: World = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("step", Mesh::from_facets(step_facets())));
    let at = Location { pos: p3(0.0, 0.0, 0.0), ..Default::default() };
    let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 12.0 };
    h.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    let def = catalog().into_iter().find(|(n, _)| *n == tool).expect("catalog tool").1;
    h.execute(&world, AddTool::new(&world, tool, def).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    (world, h)
}

fn generate(tool: &str) -> Toolpath {
    let (world, mut h) = world_with(tool);
    let params = finish(FinishPattern::Waterline, Some(1.0));
    let src = SrcRef::Entity("step".into());
    h.execute(&world, CreateOperation::new(&world, "WL", tool, src, params).expect("Waterline takes the tool"));
    h.execute(&world, GenerateOperation::new(&world, "WL").expect("generate"));
    let e = model::find_by_name(&world, "WL").expect("op");
    model::toolpath_of(&world, &e).expect("cached path")
}

/// The levels cut, top down: every Z of a level feed.
fn levels(t: &Toolpath) -> Vec<f64> {
    let mut z: Vec<f64> = t
        .path
        .moves
        .iter()
        .filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && m.from.z == m.to.z)
        .map(|m| m.to.z)
        .collect();
    z.sort_by(|a, b| b.total_cmp(a));
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    z
}

fn assert_clear(tool: &str) {
    let t = generate(tool);
    // Every level from Top (11) to Bottom (4) at the stated 1 mm, with
    // straight moves only.
    let want = [11.0, 10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0];
    let got = levels(&t);
    assert_eq!(got.len(), want.len(), "{tool}: levels {got:?}");
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-9), "{tool}: levels {got:?}");
    assert!(!t.path.has_arcs(), "{tool}: straight moves only");
    // No gouge, rapid or reach finding: the one blocking verdict is the
    // rest this cutter's verify does not measure yet.
    let blocking: Vec<&Warning> = t.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(
        blocking.iter().all(|w| matches!(w, Warning::RestUnjudged { cells: 0, claims: 0, .. })),
        "{tool}: {blocking:?}"
    );
    assert_eq!(blocking.len(), 1, "{tool}: {:?}", t.warnings);
}

/// Before #1531 the tool law refused both tools at creation, and the
/// 3D Finish arm refused any tool but a ball-nose.
#[test]
fn a_flat_end_mill_waterline_plans_clear_at_its_stepdown() {
    assert_clear("EM-0600-4FL");
}

#[test]
fn a_bull_nose_waterline_plans_clear_at_its_stepdown() {
    assert_clear("BB-0600-R1");
}

/// Before #1531 the refusal named only the ball-nose; now it names the
/// pattern that cuts with the tool, at creation and at a pattern edit.
#[test]
fn another_pattern_refuses_a_flat_tool_and_names_waterline() {
    let (world, mut h) = world_with("EM-0600-4FL");
    let src = SrcRef::Entity("step".into());
    let Err(err) = CreateOperation::new(&world, "P", "EM-0600-4FL", src.clone(), finish(FinishPattern::Parallel, None))
    else {
        panic!("a flat end mill cannot cut the Parallel pattern");
    };
    let msg = err.to_string();
    assert!(msg.contains("Parallel pattern") && msg.contains("pick the Waterline pattern"), "{msg}");
    let made = CreateOperation::new(&world, "WL", "EM-0600-4FL", src, finish(FinishPattern::Waterline, Some(1.0)));
    h.execute(&world, made.expect("Waterline takes the flat end mill"));
    let Err(err) = EditOperationParams::new(&world, "WL", finish(FinishPattern::Contour, Some(1.0))) else {
        panic!("a pattern edit meets the same door");
    };
    assert!(err.to_string().contains("pick the Waterline pattern"), "{err}");
}

/// A flat or bull-nose Waterline needs a stated stepdown, and a ball
/// refuses one: each by name, at generation, leaving no path.
#[test]
fn the_stepdown_is_stated_for_a_flat_tool_and_refused_for_a_ball() {
    for (tool, stepdown, want) in [("EM-0600-4FL", None, "set the stepdown"), ("BN-0600", Some(1.0), "clear the stepdown")] {
        let (world, mut h) = world_with(tool);
        let made = CreateOperation::new(&world, "WL", tool, SrcRef::Entity("step".into()), finish(FinishPattern::Waterline, stepdown));
        h.execute(&world, made.expect("created"));
        let Err(err) = GenerateOperation::new(&world, "WL") else {
            panic!("{tool}: generation must refuse");
        };
        assert!(err.to_string().contains(want), "{tool}: {err}");
        let e = model::find_by_name(&world, "WL").expect("op");
        assert!(model::toolpath_of(&world, &e).is_none(), "{tool}: no path is left behind");
    }
}
