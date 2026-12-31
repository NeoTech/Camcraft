//! #8921: a feed that comes out of a lean. It states an upright tool, but the tool leans where it starts and turns on the way, so
//! it does not take the disc round its path. Our own part and block.

use super::*;
use camcraft_app::cl::MoveKind;
use camcraft_app::commands::LoadMachine;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::load::DEFAULT_OPTIMAL_LOAD;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::operation::{FeatureSel, GeoSel};

/// A floor at Z10 over X 0 to 30, and a boss over X -30 to 0 with a top that falls from Z28 to Z25 at its wall.
fn stepped() -> Mesh {
    let ring = [(-30.0, 0.0), (30.0, 0.0), (30.0, 10.0), (0.0, 10.0), (0.0, 25.0), (-30.0, 28.0)];
    let q = |i: usize, y: f64| Point3::new(ring[i % 6].0, y, ring[i % 6].1);
    let sides = (0..6).flat_map(|i| [[q(i, -20.0), q(i + 1, 20.0), q(i + 1, -20.0)], [q(i, -20.0), q(i, 20.0), q(i + 1, 20.0)]]);
    let ends = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]].into_iter().flat_map(|[a, b, c]| [[q(a, -20.0), q(b, -20.0), q(c, -20.0)], [q(a, 20.0), q(c, 20.0), q(b, 20.0)]]);
    Mesh::from_facets(sides.chain(ends).map(|[a, b, c]| Triangle::new(a, b, c)).collect())
}

/// A block of 60 x 40 x 30 whose floor is roughed with a ball of 6 mm that leans up to 90 degrees off the wall of the boss.
/// Setup2 takes its stock.
fn roughed() -> Job {
    let mut job = Job { world: camcraft_app::world::new_world(), history: History::default() };
    job.history.execute(&job.world, ImportModel::from_mesh("part", stepped()));
    job.stock([60.0, 40.0, 30.0], 0.0);
    job.history.execute(&job.world, LoadMachine::builtin(&job.world, "Tilt-head 5-axis").expect("machine"));
    let tool = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    let ball = Tool { flute_len: 45.0, shank_d: 6.0, shank_len: 40.0, ..tool("BN-0600") };
    let four = Tool { diameter: 4.0, flute_len: 30.0, shank_d: 4.0, shank_len: 30.0, ..tool(MILL) };
    for (name, t) in [("Ball", ball), ("Four", four)] {
        job.history.execute(&job.world, AddTool::new(&job.world, name, t).expect("tool"));
    }
    job.history.execute(&job.world, CreateSetup::new(&job.world, None, None).expect("Setup1"));
    let part = model::find_by_name(&job.world, "part").expect("part");
    let features = model::features_of(&job.world, &part).expect("features");
    let floor = features.faces.iter().find(|f| f.normal[2] > 0.9 && (f.offset - 10.0).abs() < 1e-3).expect("the floor");
    let picked = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(floor.id) }]);
    let rough = OpParams::MultiAxisRough {
        links: Links::ROUGH3D, tolerance: 0.1, stepover: 2.5, stock_to_leave: 0.0, clearance_z: Height::fixed(60.0), retract_z: Some(Height::fixed(35.0)),
        top_z: Height::fixed(30.0), bottom_z: Height::fixed(10.0), stepdown: 10.0, feed: 800.0, plunge_feed: 200.0, climb: true, strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge, helix_radius: 1.0, optimal_load: DEFAULT_OPTIMAL_LOAD, lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: 90.0, shank_avoid: false,
        picks: Default::default(),
    };
    let op = CreateOperation::new(&job.world, "Rough", "Ball", picked, rough).expect("create");
    job.history.execute(&job.world, op);
    job.history.execute(&job.world, GenerateOperation::new(&job.world, "Rough").expect("generate"));
    let e = model::find_by_name(&job.world, "Rough").expect("operation");
    let path = model::toolpath_of(&job.world, &e).expect("path");
    assert_eq!(rapids(&path.warnings), 0, "{:?}", path.warnings);
    let leans = |a: Option<[f64; 3]>| a.is_some_and(|a| a[2] < 0.1);
    let out = path.path.moves.windows(2).filter(|w| w[1].kind == MoveKind::Feed && leans(w[0].axis) && !leans(w[1].axis) && (w[1].to.x - w[1].from.x).abs() > 20.0);
    assert!(out.count() > 0, "no feed comes out of the lean");
    job.same("Setup2", "Setup1");
    job
}

/// A mill of 4 mm goes down by a rapid to `z` at `xy`, and cuts along Y from there.
fn dive(job: &mut Job, xy: (f64, f64), z: f64) -> usize {
    let mut slot = Slot { x: (xy.0, xy.0), y: xy.1, width: 4.0, z: (z - 0.2, z - 0.6), clearance: 60.0, retract: z }.params();
    if let OpParams::Slot { b, .. } = &mut slot {
        b.y -= 8.0;
    }
    let found = job.cut("Dive", "Four", slot).expect("path");
    let e = model::find_by_name(&job.world, "Dive").expect("operation");
    let down = model::toolpath_of(&job.world, &e).expect("path").path.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.to == Point3::new(xy.0, xy.1, z));
    assert!(down, "no rapid down to Z{z}");
    rapids(&found)
}

/// The ball lies along X at Z20 to Z26 where it leaves the wall, so the block stands from there up to Z30 over the boss.
#[test]
fn a_feed_that_comes_out_of_a_lean_does_not_open_the_stock_over_the_boss() {
    for (y, z) in [(-2.0, 26.1), (-2.0, 26.6), (3.0, 26.1), (3.0, 26.6)] {
        assert!(dive(&mut roughed(), (-0.5, y), z) > 0, "Y{y} Z{z}: more than 3 mm of the block stand there");
    }
}

/// The floor passes of the same rough are upright all along: what they open stays open.
#[test]
fn a_rapid_over_the_floor_that_the_upright_passes_cut_is_clear() {
    for (x, y) in [(16.0, 3.0), (10.0, 0.0), (16.0, 8.0)] {
        assert_eq!(dive(&mut roughed(), (x, y), 12.0), 0, "X{x} Y{y}");
    }
}
