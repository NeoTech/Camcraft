//! #9412: Setup2 takes the uncut round bar of Setup1, and the operation is on the
//! stock. The checks read the box of the bar's mesh of 32 sides. With a side of the
//! mesh on top the bar is higher than that box: 0.24 mm on 100 mm, 0.72 mm on
//! 300 mm. A rapid down to R in that metal, and a hop there, posted.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9412): covers app::operation (job, round_top), sim::verify
//! (round_bar), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupStockSource, SetStock};
use camcraft_app::cl::MoveKind;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_axis_angle, quat_mul};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The turn of the bar about its own axis, in degrees: a corner of the mesh on
/// top, or the middle of a side there.
const TURNS: [f64; 2] = [0.0, 5.625];
const LENGTH: f64 = 120.0;

/// Why the program is refused, at generation or at the post; `None`: it posts.
type Refusal = Option<String>;

fn add(w: &World, h: &mut History, name: &str, tool: &str, params: OpParams) -> Refusal {
    h.execute(w, CreateOperation::new(w, name, tool, SrcRef::Stock, params).expect("create"));
    match GenerateOperation::new(w, name) {
        Ok(c) => {
            h.execute(w, c);
            None
        }
        Err(e) => Some(format!("{e:?}")),
    }
}

/// Setup1 with `shape` at `at`, and Setup2 that takes it. `cut`: Setup1 has a slot
/// 4 mm deep under Z `cut`, across the bar near its end.
fn bench(shape: StockShape, at: Location, cut: Option<f64>) -> (World, History) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    let thin = Tool { diameter: 6.0, flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    h.execute(&w, AddTool::new(&w, "Drill", thin).expect("tool"));
    h.execute(&w, AddTool::new(&w, "Mill", long_mill()).expect("tool"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, shape, at).expect("stock"));
    if let Some(top) = cut {
        let mut params = slot(0.0, 6.0);
        if let OpParams::Slot { a, b, clearance_z, top_z, bottom_z, .. } = &mut params {
            (*a, *b) = (Point2::new(-8.0, 50.0), Point2::new(8.0, 50.0));
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(top + 25.0), Height::fixed(top), Height::fixed(top - 4.0));
        }
        assert_eq!(add(&w, &mut h, "Slot1", "Mill", params), None);
    }
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
    (w, h)
}

/// A bar that lies along Y on Z0, so its true top is at Z `dia`.
fn lying(dia: f64, turn: f64) -> (StockShape, Location) {
    let lay = quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2);
    let rot = quat_mul(lay, quat_from_axis_angle(2, turn.to_radians()));
    (StockShape::Cylinder { diameter: dia, height: LENGTH }, Location { pos: Point3::new(0.0, -LENGTH / 2.0, dia / 2.0), rot })
}

/// 6 mm holes in Setup2 with R at `r_plane`, 10 mm deep, and Clearance at `clearance`.
fn holes(w: &World, h: &mut History, at: &[(f64, f64)], r_plane: f64, clearance: f64) -> Refusal {
    let mut params = drill(0.0, r_plane, 3.0);
    if let OpParams::Drill { holes, clearance_z, retract_z, top_z, .. } = &mut params {
        let one = holes[0];
        *holes = at.iter().map(|&(x, y)| camcraft_app::drilling::Hole { xy: Point2::new(x, y), entry_z: r_plane, floor_z: r_plane - 10.0, ..one }).collect();
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(clearance), Some(Height::fixed(r_plane)), Height::fixed(r_plane));
    }
    add(w, h, "Drill1", "Drill", params).or_else(|| posting::post_setup_unwritten(w).err().map(|e| format!("{e:?}")))
}

const ON_TOP: [(f64, f64); 2] = [(0.0, -30.0), (0.0, 30.0)];

/// The rows of the issue, also for a bar that Setup1 did cut.
#[test]
fn a_rapid_under_the_true_top_of_a_carried_bar_does_not_post() {
    for dia in [100.0, 300.0] {
        for turn in TURNS {
            for cut in [None, Some(dia)] {
                for (under, held) in [(1.0, true), (0.7, true), (0.4, true), (0.1, true), (0.02, true), (-0.05, false)] {
                    let (shape, at) = lying(dia, turn);
                    let (w, mut h) = bench(shape, at, cut);
                    let refusal = holes(&w, &mut h, &ON_TOP, dia - under, dia + 20.0);
                    assert_eq!(refusal.is_some(), held, "{dia} mm turned {turn}, cut {cut:?}, R {under} mm under the top: {refusal:?}");
                    // Where Setup1 did not cut, generate refuses it, with the true top.
                    let named = format!("stock top Z {dia:.3}");
                    assert!(!held || cut.is_some() || refusal.as_ref().is_some_and(|r| r.contains(&named)), "{named}: {refusal:?}");
                }
            }
        }
    }
}

/// The top of a box and of an upright round is exact: the verdicts stay.
#[test]
fn a_flat_top_that_is_carried_keeps_its_verdicts() {
    for shape in [StockShape::Box { dx: 80.0, dy: 100.0, dz: 30.0 }, StockShape::Cylinder { diameter: 100.0, height: 30.0 }] {
        for (under, held) in [(0.02, true), (0.0, false)] {
            let at = Location { pos: Point3::ZERO, rot: quat_from_axis_angle(2, TURNS[1].to_radians()) };
            let (w, mut h) = bench(shape.clone(), at, None);
            let refusal = holes(&w, &mut h, &ON_TOP, 30.0 - under, 50.0);
            assert_eq!(refusal.is_some(), held, "{shape:?}, R {under} mm under the top: {refusal:?}");
        }
    }
}

/// The limit that the decision file names (#9709): the box of the bar has one top, so a
/// hole beside the crest is held at the true top too, also where it is clear. The metal
/// under a 6 mm drill at X27 ends at Z298.07. A repair of #9709 changes this row.
#[test]
fn a_hole_beside_the_crest_is_held_at_the_true_top() {
    for turn in TURNS {
        for (r_plane, held) in [(299.5, true), (300.05, false)] {
            let (shape, at) = lying(300.0, turn);
            let (w, mut h) = bench(shape, at, None);
            let refusal = holes(&w, &mut h, &[(27.0, 30.0)], r_plane, 320.0);
            assert_eq!(refusal.is_some(), held, "turned {turn}, R {r_plane}: {refusal:?}");
            assert!(!held || refusal.as_ref().is_some_and(|r| r.contains("stock top Z 300.000")), "turned {turn}: {refusal:?}");
        }
    }
}

/// The paths read the same box as the checks: a Face on the bar goes out past the true
/// round and starts its levels at the true top, for each turn of the mesh.
#[test]
fn a_face_on_a_carried_bar_cuts_out_to_the_true_round() {
    for turn in TURNS {
        let (shape, at) = lying(100.0, turn);
        let (w, mut h) = bench(shape, at, None);
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 3.0,
            clearance_z: Height::fixed(120.0),
            cut_z: Height::fixed(98.0),
            top_z: None,
            stepdown: Some(0.5),
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        assert_eq!(add(&w, &mut h, "Face1", "Mill", face), None, "turned {turn}");
        let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Face1").expect("op")).expect("path");
        let level = |m: &&camcraft_app::cl::Move| m.kind != MoveKind::Rapid && (m.to.z - m.from.z).abs() < 1e-9;
        let first = tp.path.moves.iter().filter(level).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
        let out = tp.path.moves.iter().filter(level).map(|m| m.to.x.abs()).fold(0.0, f64::max);
        // The mill is 6 mm wide: its center goes one radius past the round.
        assert!((first - 99.5).abs() < 1e-6, "turned {turn}: the first level is at Z{first}");
        assert!((out - 53.0).abs() < 1e-6, "turned {turn}: the rows end at X{out}");
    }
}

/// #9787 (1): a Slot in Setup2 with Retract 0.4 mm under the true top of a carried
/// round bar is held on both turns of the mesh.
#[test]
fn a_slot_with_retract_under_the_true_top_is_held() {
    for dia in [100.0, 300.0] {
        for turn in TURNS {
            let (shape, at) = lying(dia, turn);
            let (w, mut h) = bench(shape, at, None);
            let mut params = slot(0.0, 8.0);
            if let OpParams::Slot { a, b, clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut params {
                (*a, *b) = (Point2::new(-8.0, 0.0), Point2::new(8.0, 0.0));
                *stepdown = 1.5;
                (*clearance_z, *retract_z, *top_z, *bottom_z) = (
                    Height::fixed(dia + 20.0),
                    Some(Height::fixed(dia - 0.4)),
                    Height::fixed(dia - 2.4),
                    Height::fixed(dia - 6.0),
                );
            }
            let refusal = add(&w, &mut h, "Slot2", "Mill", params)
                .or_else(|| posting::post_setup_unwritten(&w).err().map(|e| format!("{e:?}")));
            assert!(refusal.is_some(), "{dia} mm turned {turn}: Slot with Retract 0.4 mm under top posted without refusal");
        }
    }
}

/// #9787 (1): a Circular in Setup2 with Retract 0.15 mm under the crest of a carried
/// round bar lifts its first rapid to the true top.
#[test]
fn a_circular_with_retract_under_the_crest_lifts_first_rapid_to_true_top() {
    for turn in TURNS {
        let (shape, at) = lying(100.0, turn);
        let (w, mut h) = bench(shape, at, None);
        let params = OpParams::Circular {
            pass_start: Default::default(),
            links: camcraft_app::links::Links::PLANAR,
            center: Point2::new(0.0, 0.0),
            radius: 10.0,
            vault: false,
            stepover: 2.0,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(120.0),
            retract_z: Some(Height::fixed(99.85)),
            top_z: Height::fixed(99.85),
            bottom_z: Height::fixed(95.0),
            stepdown: 2.0,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            entry: camcraft_app::machining3d::Entry3D::Plunge,
            helix_radius: 1.0,
            tilt: None,
            picks: Default::default(),
        };
        let refusal = add(&w, &mut h, "Circ1", "Mill", params);
        assert_eq!(refusal, None, "turned {turn}: Circular refused: {refusal:?}");
        let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Circ1").expect("op")).expect("path");
        let first_rapid_z = tp
            .path
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Rapid)
            .map(|m| m.to.z)
            .next()
            .expect("first rapid");
        assert!(first_rapid_z >= 100.0 - 1e-6, "turned {turn}: first rapid ended at Z{first_rapid_z}, expected >= 100.0");
    }
}

/// #9787 (1): a Drill in Setup3 that takes Setup2 with no cut in the chain is held
/// against the true top of the carried round bar.
#[test]
fn a_drill_in_setup3_taking_setup2_with_no_cut_is_held() {
    for turn in TURNS {
        let (shape, at) = lying(100.0, turn);
        let (w, mut h) = bench(shape, at, None);
        h.execute(&w, CreateSetup::new(&w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup3", StockSource::FromPrevious).expect("carry3"));
        h.execute(&w, ActivateSetup::new(&w, Some("Setup3")).expect("activate3"));
        let refusal = holes(&w, &mut h, &ON_TOP, 99.6, 120.0);
        assert!(
            refusal.as_ref().is_some_and(|r| r.contains("stock top Z 100.000")),
            "turned {turn}: Setup3 Drill should be held at stock top Z 100.000, got {refusal:?}"
        );
    }
}

/// #9787 (2): pins `*stock_aabb = Some((lo, hi))` in `round_top::hold_carried`.
/// On a 100 mm bar turned 5.625 deg, the mesh bottom is Z 0.241 while the true
/// round bottom is Z 0.0. A through hole ending at Z 0.1 must not report
/// "Break-through below stock:".
#[test]
fn carried_round_true_bottom_suppresses_false_break_through_note() {
    let (shape, at) = lying(100.0, TURNS[1]);
    let (w, mut h) = bench(shape, at, None);
    let long = Tool { diameter: 6.0, flute_len: 120.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    h.execute(&w, AddTool::new(&w, "LongDrill", long).expect("tool"));
    let mut params = drill(0.0, 100.5, 3.0);
    if let OpParams::Drill { holes, clearance_z, retract_z, top_z, break_through, break_through_from, .. } = &mut params {
        let one = holes[0];
        *holes = vec![camcraft_app::drilling::Hole { xy: Point2::new(0.0, 0.0), entry_z: 100.0, floor_z: 0.1, through: true, ..one }];
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(120.0), Some(Height::fixed(100.5)), Height::fixed(100.0));
        *break_through = Some(0.0);
        *break_through_from = camcraft_app::drilling::BreakThroughFrom::Tip;
    }
    assert_eq!(add(&w, &mut h, "Thru1", "LongDrill", params), None);
    let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Thru1").expect("op")).expect("path");
    let bad = tp.path.notes.iter().find(|n| n.starts_with(camcraft_motion::break_through::BELOW_STOCK_NOTE));
    assert_eq!(bad, None, "unexpected below-stock note for tip at Z 0.1 above true bottom Z 0.0: {bad:?}");
}

/// #9787 (3): a second slot in a channel that Setup2 cut across the crest, with
/// Retract under the true top. Currently the corner-on-top mesh posts while the
/// side-on-top mesh (whose `material.facets` becomes `cube(lo, hi)` via
/// `round_top::hold_carried`) is refused at rapid move 1; documented in
/// `docs/decisions/9412-carried-round-source.md`.
#[test]
fn second_slot_in_channel_across_crest_side_vs_corner() {
    let mut results = Vec::new();
    for turn in TURNS {
        let (shape, at) = lying(100.0, turn);
        let (w, mut h) = bench(shape, at, None);
        let mut channel = slot(0.0, 12.0);
        if let OpParams::Slot { a, b, clearance_z, top_z, bottom_z, .. } = &mut channel {
            (*a, *b) = (Point2::new(-8.0, 0.0), Point2::new(8.0, 0.0));
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(120.0), Height::fixed(100.0), Height::fixed(96.0));
        }
        assert_eq!(add(&w, &mut h, "Channel", "Mill", channel), None, "turned {turn}");
        let mut second = slot(0.0, 8.0);
        if let OpParams::Slot { a, b, clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut second {
            (*a, *b) = (Point2::new(-6.0, 0.0), Point2::new(6.0, 0.0));
            *stepdown = 1.0;
            (*clearance_z, *retract_z, *top_z, *bottom_z) = (
                Height::fixed(120.0),
                Some(Height::fixed(99.5)),
                Height::fixed(96.0),
                Height::fixed(94.0),
            );
        }
        let refusal = add(&w, &mut h, "SecondSlot", "Mill", second)
            .or_else(|| posting::post_setup_unwritten(&w).err().map(|e| format!("{e:?}")));
        results.push(refusal);
    }
    let [corner, side]: [Refusal; 2] = results.try_into().expect("two turns");
    assert_eq!(corner, None, "corner-on-top unexpectedly refused: {corner:?}");
    assert!(
        side.as_ref().is_some_and(|r| r.contains("rapid move 1 travels through stock")),
        "side-on-top refusal changed: {side:?}"
    );
}
