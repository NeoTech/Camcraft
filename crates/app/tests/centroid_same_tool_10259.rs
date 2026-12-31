//! #10259: two operations with the same tool on the Centroid CNC12 Mill post. The first one
//! is on a ridge beside the block and ends at its Retract, under the stock top. The second one
//! is on a ridge in a channel of the block. The program must go up to the clearance height of
//! the second operation before it goes across the wall of the channel.
//!
//! Provenance: our own synthetic fixture (the parts and the job of the issue); no vendor material.
//!
//! Gate map (#10259): covers assets/posts/centroid-mill.cps, app::posting.
//! Lane shape: seconds.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SelectPost, SetStock, SetStockSourceOnly};
use camcraft_app::geometry::feature;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

const TOP: f64 = 40.0;
const STOCK_TOP: f64 = 44.0;
const CLEARANCE: f64 = 60.0;
const RETRACT: f64 = 42.0;

/// The block with a channel along X, 32 mm wide, its floor at Z40.5.
fn channelled() -> Mesh {
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, STOCK_TOP), (16.0, STOCK_TOP), (16.0, 40.5), (-16.0, 40.5), (-16.0, STOCK_TOP), (-20.0, STOCK_TOP)];
    let p = |x: f64, i: usize| Point3::new(x, ring[i % 8].0, ring[i % 8].1);
    let mut t: Vec<Triangle> = (0..8).flat_map(|i| [Triangle::new(p(-20.0, i), p(-20.0, i + 1), p(20.0, i + 1)), Triangle::new(p(-20.0, i), p(20.0, i + 1), p(20.0, i))]).collect();
    for [a, b, c] in [[0, 1, 4], [0, 4, 5], [1, 2, 3], [1, 3, 4], [0, 5, 6], [0, 6, 7]] {
        t.extend([Triangle::new(p(20.0, a), p(20.0, b), p(20.0, c)), Triangle::new(p(-20.0, a), p(-20.0, c), p(-20.0, b))]);
    }
    Mesh::from_facets(t)
}

/// A part with a ridge along X at Y `y`, with the same slope to each side.
fn roof(y: f64) -> Mesh {
    let ring = [(-5.0, 0.0), (5.0, 0.0), (5.0, TOP - 5.0), (0.0, TOP), (-5.0, TOP - 5.0)];
    let p = |x: f64, i: usize| Point3::new(x, y + ring[i % 5].0, ring[i % 5].1);
    let mut t: Vec<Triangle> = (0..5).flat_map(|i| [Triangle::new(p(-12.0, i), p(-12.0, i + 1), p(12.0, i + 1)), Triangle::new(p(-12.0, i), p(12.0, i + 1), p(12.0, i))]).collect();
    for [a, b, c] in [[0, 1, 2], [0, 2, 4], [2, 3, 4]] {
        t.extend([Triangle::new(p(12.0, a), p(12.0, b), p(12.0, c)), Triangle::new(p(-12.0, a), p(-12.0, c), p(-12.0, b))]);
    }
    Mesh::from_facets(t)
}

fn contour() -> OpParams {
    OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(CLEARANCE),
        retract_z: Some(Height::fixed(RETRACT)),
        top_z: Height::fixed(TOP + 1.0),
        bottom_z: Height::fixed(TOP - 1.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 75.0,
        shank_avoid: false,
        picks: Default::default(),
    }
}

/// The posted program of the job: a contour at Y60 with tool "Ball", then one at Y0 with `second`.
fn program(second: &str) -> String {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, ImportModel::from_mesh("blank", channelled()));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Centroid CNC12 Mill".into())).expect("post"));
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "Ball", ball.clone()).expect("ball"));
    if second != "Ball" {
        h.execute(&world, AddTool::new(&world, second, ball).expect("second ball"));
    }
    for (op, part, y, tool) in [("Beside", "out", 60.0, "Ball"), ("Channel", "in", 0.0, second)] {
        h.execute(&world, ImportModel::from_mesh(part, roof(y)));
        let f = model::features_of(&world, &model::find_by_name(&world, part).expect("part")).expect("features");
        let ridge = feature::chains(&f).into_iter().find(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(|p| (p[2] - TOP).abs() < 1e-6 && (p[1] - y).abs() < 1e-6)
        });
        let ridge = GeoSel { entity: part.into(), feature: FeatureSel::Chain(ridge.expect("the ridge").id) };
        h.execute(&world, CreateOperation::new(&world, op, tool, SrcRef::Selection(vec![ridge]), contour()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, op).expect("generate"));
    }
    posting::post_setup_unwritten(&world).expect("the job posts").program
}

/// The lines of the second operation, from its name to the first move that states X.
fn way_in(program: &str) -> Vec<String> {
    let lines: Vec<&str> = program.lines().collect();
    let from = lines.iter().position(|l| l.contains("Channel")).expect("the second operation");
    let across = lines[from..].iter().position(|l| l.starts_with("G00 X")).expect("a rapid across");
    lines[from..=from + across].iter().map(|l| (*l).to_string()).collect()
}

#[test]
fn the_same_tool_goes_up_to_the_clearance_before_it_goes_across() {
    let program = program("Ball");
    assert!(!program.contains("T2"), "one tool: {program}");
    let way = way_in(&program);
    assert_eq!(way[way.len() - 2], "G00 Z60.", "{program}");
    assert_eq!(way.last().expect("across"), "G00 X-11.976 Y0.", "{program}");
    let after: Vec<&str> = program.lines().skip_while(|l| *l != "G00 X-11.976 Y0.").skip(1).take(1).collect();
    assert_eq!(after, ["G00 Z42."], "down after the traverse: {program}");
}

#[test]
fn a_tool_change_between_the_two_keeps_its_own_order() {
    let program = program("Other");
    let lines: Vec<&str> = program.lines().collect();
    let change = lines.iter().position(|l| *l == "M06" ).expect("a change");
    let change = change + 1 + lines[change + 1..].iter().position(|l| *l == "M06").expect("the second change");
    let moves: Vec<&str> = lines[change..].iter().copied().filter(|l| l.starts_with("G00 ")).take(2).collect();
    assert_eq!(moves, ["G00 X-11.976 Y0.", "G00 Z42."], "{program}");
    assert!(!program.contains("G00 Z60.\nG00 X-11.976 Y0."), "no lift is added: {program}");
}
