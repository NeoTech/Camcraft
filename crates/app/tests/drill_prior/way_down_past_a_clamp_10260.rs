//! #10260: a clamp over the tip of a leaning tool. The path of a Multi-Axis
//! Contour opens with a rapid of no length at its Retract height, and the post sends the way down
//! to it from the clearance height. The tool ends clear of the clamp and goes through it on the
//! way. The block of that way has the rotary words too, so the head turns from upright to its lean
//! while the tool goes down: a clamp in that turn is hit as well. The finding is on move 0 and the post refuses, at generation and at the post, also for a
//! clamp that comes after generation.
//!
//! Provenance: our own synthetic fixture (the block and the part of #10187, the boxes of the
//! issue); no vendor material.
//!
//! Gate map (#10260): covers sim::verify::posted_start, app::operation (posted_opening, first_traverse, generate), app::fixture_struck, app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetFixtureFixed, SetSetupWcsFromPivot, SetStock, SetStockSourceOnly, TagFixture};
use camcraft_app::fixture_clearance::{self, ClearanceStatus};
use camcraft_app::geometry::{Point3, cube, feature};
use camcraft_app::machine::{Machine, parse_mch};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::World;

use super::first_rapid_10187::{CLEARANCE, TOP, WIDE, channelled, contour, inside};

/// The Retract of the issue: in the open channel, 2 mm under the top of the block.
const RETRACT: f64 = 42.0;

type Box3 = ([f64; 3], [f64; 3]);

/// Over the tip: the tool passes it on the way down and ends under it.
const OVER: Box3 = ([6.0, -8.0, 52.0], [18.0, 5.5, 58.0]);
/// In the tool where the first rapid ends.
const AT_THE_END: Box3 = ([6.0, 8.0, 46.0], [18.0, 14.0, 58.0]);
/// In the tool only while the head turns. The law reads the ball as a flat end: that end, leaning, comes to
/// Y 2.88 and goes past this clamp.
const IN_THE_TURN: Box3 = ([6.0, -8.0, 52.0], [18.0, 2.7, 59.9]);
/// Beside the way: the upright ball ends at Y 2, and a leaning one is further away.
const BESIDE: Box3 = ([6.0, -8.0, 52.0], [18.0, 1.0, 58.0]);
const FAR: Box3 = ([60.0, 60.0, 0.0], [70.0, 70.0, 58.0]);

struct Job {
    world: World,
    h: History,
}

impl Job {
    /// The contour on the edge at Y 5 in a block with an open channel, not generated yet.
    fn new() -> Job {
        Self::new_at(CLEARANCE, None)
    }

    fn new_at(clearance: f64, custom: Option<Machine>) -> Job {
        let (world, mut h) = (camcraft_app::world::new_world(), History::default());
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, ImportModel::from_mesh("blank", channelled(WIDE)));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
        match custom {
            Some(m) => { h.execute(&world, LoadMachine::new(&world, "custom".into(), Some(m)).expect("machine")); }
            None => { h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine")); }
        }
        let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "Ball", ball).expect("ball"));
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-12.0, -5.0, 0.0), Point3::new(12.0, 5.0, TOP))));
        let f = model::features_of(&world, &model::find_by_name(&world, "part").expect("part")).expect("features");
        let on = |p: &[f64; 3]| (p[2] - TOP).abs() < 1e-6 && (p[1] - 5.0).abs() < 1e-6;
        let edge = feature::chains(&f).into_iter().find(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(on)
        });
        let edge = GeoSel { entity: "part".into(), feature: FeatureSel::Chain(edge.expect("the top edge").id) };
        let mut params = contour(RETRACT);
        if let OpParams::MultiAxisContour { clearance_z, .. } = &mut params {
            *clearance_z = Height::fixed(clearance);
        }
        h.execute(&world, CreateOperation::new(&world, "Edge", "Ball", SrcRef::Selection(vec![edge]), params).expect("create"));
        Job { world, h }
    }

    fn body(&mut self, name: &str, (lo, hi): Box3) {
        let mesh = cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]));
        self.h.execute(&self.world, ImportModel::from_mesh(name, mesh));
    }

    fn clamp(&mut self, at: Box3) {
        self.body("Clamp", at);
        self.h.execute(&self.world, TagFixture::new(&self.world, "Clamp", None).expect("tag"));
    }

    fn generate(&mut self) {
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Edge").expect("generate"));
    }

    /// The first move and the findings of the generation.
    fn cached(&self) -> (Move, Vec<Warning>) {
        let tp = model::toolpath_of(&self.world, &model::find_by_name(&self.world, "Edge").expect("op")).expect("path");
        (tp.path.moves[0], tp.warnings.clone())
    }

    fn post(&self) -> Result<String, String> {
        posting::post_setup_unwritten(&self.world).map(|p| format!("{p:?}")).map_err(|e| format!("{e:?}"))
    }
}

fn hits_the_clamp_first(warns: &[Warning]) -> bool {
    warns.iter().any(|w| matches!(w, Warning::FixtureHit { at: 0, .. }))
}

/// How deep the tool goes into the box: on the way down with its lean held, on the way down with the
/// head in its turn from upright, and where the way ends. A grid of 0.25 mm in the box, and the tool
/// as a capsule. It reads no code of the laws.
fn depths(first: &Move, (lo, hi): Box3) -> [f64; 3] {
    let axis = first.axis.expect("a leaning tool");
    let side = axis[0].hypot(axis[1]);
    let lean = side.atan2(axis[2]);
    let deep_at = |z: f64, share: f64| {
        let (sin, cos) = (lean * share).sin_cos();
        let (t, a) = ([first.to.x, first.to.y, z], [axis[0] / side * sin, axis[1] / side * sin, cos]);
        let n = |k: usize| ((hi[k] - lo[k]) / 0.25).round() as i32;
        let mut deep = f64::NEG_INFINITY;
        for ix in 0..=n(0) {
            for iy in 0..=n(1) {
                for iz in 0..=n(2) {
                    let p = [lo[0] + 0.25 * f64::from(ix), lo[1] + 0.25 * f64::from(iy), lo[2] + 0.25 * f64::from(iz)];
                    deep = deep.max(inside(p, t, a));
                }
            }
        }
        deep
    };
    let steps = ((CLEARANCE - first.to.z) / 0.5).round() as i32;
    let way = |turns: bool| {
        let at = |s: i32| {
            let share = f64::from(s) / f64::from(steps);
            deep_at(CLEARANCE + (first.to.z - CLEARANCE) * share, if turns { share } else { 1.0 })
        };
        (0..=steps).map(at).fold(f64::NEG_INFINITY, f64::max)
    };
    [way(false), way(true), deep_at(first.to.z, 1.0)]
}

/// The three rows of the issue, a clamp that only the turn of the head meets, and one beside the way.
#[test]
fn a_clamp_on_the_way_down_holds_the_post_and_one_beside_it_does_not() {
    for (at, in_the_tool) in [(OVER, [true, true, false]), (AT_THE_END, [true; 3]), (IN_THE_TURN, [false, true, false]), (BESIDE, [false; 3]), (FAR, [false; 3])] {
        let on_the_way = in_the_tool.contains(&true);
        let mut job = Job::new();
        job.clamp(at);
        job.generate();
        let (first, warns) = job.cached();
        assert!(first.from == first.to && first.to.z == RETRACT, "{first:?}");
        let deep = depths(&first, at);
        assert_eq!(deep.map(|d| d > 0.0), in_the_tool, "{at:?}: {deep:.3?} mm on the way with the lean held, in the turn, at the end");
        assert_eq!(hits_the_clamp_first(&warns), on_the_way, "{at:?}: {warns:?}");
        let posted = job.post();
        assert_eq!(posted.is_err(), on_the_way, "{at:?}: {posted:?}");
        if let Err(why) = posted {
            assert!(why.contains("Clamp"), "{why}");
        }
    }
}

/// A tag makes no path stale, so the gate reads the clamp itself, and the report of the fixtures too.
#[test]
fn a_clamp_that_comes_after_generation_holds_the_post() {
    for (at, held) in [(OVER, true), (IN_THE_TURN, true), (BESIDE, false)] {
        let mut job = Job::new();
        job.generate();
        assert!(job.post().is_ok(), "no clamp: {:?}", job.post());
        job.clamp(at);
        let found = posting::fixture_findings(&job.world).expect("read");
        assert!(found.unjudged.is_empty(), "{found:?}");
        assert_eq!(found.hits.iter().any(|(_, w)| hits_the_clamp_first(std::slice::from_ref(w))), held, "{at:?}: {found:?}");
        let posted = job.post();
        assert_eq!(posted.is_err(), held, "{at:?}: {posted:?}");
        if let Err(why) = posted {
            assert!(why.contains("Clamp"), "{why}");
        }
    }
}

/// BLOCKER 1 regression (#9847): a tilted retract up through a clamp stays caught even when clearance > WayOut::over.
#[test]
fn a_high_clearance_does_not_mask_a_tilted_retract_clamp_hit() {
    let over_end: Box3 = ([-16.0, 2.0, 50.0], [-8.0, 9.5, 56.0]);
    for (at, held) in [(over_end, true), (FAR, false)] {
        let mut job = Job::new_at(350.0, None);
        job.clamp(at);
        job.generate();
        let posted = job.post();
        assert_eq!(posted.is_err(), held, "{at:?}: {posted:?}");
        if let Err(why) = posted {
            assert!(why.contains("Z retract") && why.contains("fixture"), "{why}");
        }
    }
}

fn rtcp_ac_trunnion() -> Machine {
    let json = r#"{
  "general": { "model": "TEST RTCP AC TRUNNION", "vendor": "Camcraft", "kind": "mill", "post": "Fanuc" },
  "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "sign_convention": "tool_rh",
    "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
      { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "pivot": [0.0, 0.0, -200.0],
        "travel": { "min": -120.0, "max": 120.0 }, "nose_to_axis": 200.0, "axis_to_table": 300.0,
        "parts": [{ "id": "c", "name": "C", "type": "rotary", "axis": [0.0, 0.0, 1.0], "offset": [0.0, 0.0, -40.0], "travel": { "min": -360.0, "max": 360.0 } }] },
      { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 },
        "parts": [{ "id": "y", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }] },
      { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -400.0, "max": 400.0 }, "safe_retract": 0.0,
        "parts": [{ "id": "head", "name": "head", "type": "head", "spindle": { "min_speed": 1000.0, "max_speed": 20000.0 } }] }
    ] }]
  } },
  "controller": { "rtcp": true, "synced_configuration": { "parts": { "X": { "coordinate": 0 }, "Y": { "coordinate": 1 }, "Z": { "coordinate": 2 }, "A": { "coordinate": 3 }, "C": { "coordinate": 4 } } } },
  "tooling": { "number_of_tools": 8 }
}"#;
    parse_mch(json).expect("RTCP AC trunnion parses")
}

/// BLOCKER 2 (#10260): on an AC trunnion, fixed clamps on both the held descent and the turning descent hold the post.
#[test]
fn an_ac_trunnion_catches_fixed_clamps_on_both_held_and_turning_descents() {
    let held_box: Box3 = ([6.0, -48.0, 86.0], [18.0, -38.0, 94.0]);
    let turn_box: Box3 = ([6.0, -14.0, 152.0], [18.0, -4.0, 162.0]);
    for (clearance, at, held) in [(125.0, held_box, true), (180.0, turn_box, true), (180.0, FAR, false)] {
        for after_gen in [false, true] {
            let mut job = Job::new_at(clearance, Some(rtcp_ac_trunnion()));
            if !after_gen {
                job.clamp(at);
                job.h.execute(&job.world, SetFixtureFixed::new(&job.world, "Clamp", true).expect("fixed"));
            }
            job.generate();
            if after_gen {
                job.clamp(at);
                job.h.execute(&job.world, SetFixtureFixed::new(&job.world, "Clamp", true).expect("fixed"));
            }
            let found = posting::fixture_findings(&job.world).expect("read");
            assert!(found.unjudged.is_empty(), "clearance={clearance} after={after_gen}: {found:?}");
            assert_eq!(found.hits.iter().any(|(_, w)| hits_the_clamp_first(std::slice::from_ref(w))), held, "clearance={clearance} after={after_gen}: {found:?}");
            let posted = job.post();
            assert_eq!(posted.is_err(), held, "clearance={clearance} after={after_gen}: {posted:?}");
        }
    }
    // Non-RTCP `pass_moves` with `entry == None` preserves move 0's `from` height (`CLEARANCE -> RETRACT`).
    let m = rtcp_ac_trunnion();
    let camcraft_app::fixture_chain::ChainRead::Chain(cm) = camcraft_app::fixture_chain::chain_of(&m) else { panic!("chain") };
    let a45 = std::f64::consts::FRAC_1_SQRT_2;
    let way = Toolpath::new(vec![Move::new(MoveKind::Rapid, Point3::new(11.976, 5.0, 125.0), Point3::new(11.976, 5.0, RETRACT), None).with_axis([0.0, -a45, a45])]);
    let chain = camcraft_app::fixture::chain_turning(&cm, &way, [0.0; 3], camcraft_app::fixture_chain::Posting::Simultaneous { entry: None });
    let s = chain.track.first().expect("move 0 stretch");
    assert!((s.tip[0].z - 125.0).abs() < 1e-6 && (s.tip[1].z - RETRACT).abs() < 1e-6, "{s:?}");
}

/// BLOCKER 3 (#9833): a saved 1-rotary machine with `turns_part = None` refuses a fixed clamp on the way down as unjudged.
#[test]
fn an_unstated_lone_rotary_refuses_a_fixed_clamp_on_the_way_down() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/linuxcnc-4axis.mch");
    let mut m = parse_mch(&std::fs::read_to_string(&p).expect("linuxcnc-4axis")).expect("parses");
    for a in m.axes.iter_mut().filter(|a| a.rotary) {
        a.turns_part = None;
    }
    let mut job = Job::new_at(125.0, Some(m));
    job.h.execute(&job.world, SetSetupWcsFromPivot::new(&job.world, "Setup1", Some([0.0; 3])).expect("pivot"));
    job.generate();
    job.clamp(([6.0, -75.0, 74.0], [18.0, -65.0, 82.0]));
    job.h.execute(&job.world, SetFixtureFixed::new(&job.world, "Clamp", true).expect("fixed"));
    let found = posting::fixture_findings(&job.world).expect("read");
    assert!(!found.unjudged.is_empty(), "must not clear silently: {found:?}");
    assert!(job.post().is_err(), "unstated rotary must refuse post");
}

/// BLOCKER 4 (#7223): `fixture_clearance::for_setup` reports `Collision` rather than `Pass` for clamps on the held and turning way down.
#[test]
fn fixture_clearance_reports_collision_on_the_way_down() {
    for (at, want) in [(OVER, ClearanceStatus::Collision), (IN_THE_TURN, ClearanceStatus::Collision), (FAR, ClearanceStatus::Pass)] {
        let mut job = Job::new();
        job.clamp(at);
        job.generate();
        let rep = fixture_clearance::for_setup(&job.world, None);
        assert_eq!(rep.status, want, "{at:?}: {rep:?}");
        if want == ClearanceStatus::Collision {
            assert_eq!(rep.operations[0].entries[0].clearance.move_index, 0, "{at:?}: {rep:?}");
        }
    }
}
