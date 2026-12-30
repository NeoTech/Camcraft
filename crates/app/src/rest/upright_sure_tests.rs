//! Tests of the sure grid of a carried stock (#10114): each lowered cell is inside the slot that an earlier setup cut,
//! and what is no proof is left out. Provenance: our own synthetic block.

use super::*;
use crate::cl::{ArcPlane, MoveKind};
use crate::commands::{AddTool, AlignPartToSetup, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use crate::geometry::cube;
use crate::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use crate::rest::prior_plan;
use crate::schema::{Location, PatternKind, PatternOrder};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;

const SIZE: [f64; 3] = [100.0, 40.0, 30.0];
const FLOOR: f64 = 24.0;

fn turn(angles: [f64; 3]) -> CarryTurn {
    let [a, b, c] = angles.map(f64::to_radians);
    let ((sa, ca), (sb, cb), (sc, cc)) = (a.sin_cos(), b.sin_cos(), c.sin_cos());
    let r = [[cc * cb, cc * sb * sa - sc * ca, cc * sb * ca + sc * sa], [sc * cb, sc * sb * sa + cc * ca, sc * sb * ca - cc * sa], [-sb, cb * sa, cb * ca]];
    CarryTurn::from_matrix(r, [3.0, -2.0, 5.0]).expect("a turn")
}

/// Setup1 cuts a slot 10 mm wide along X from X-20 to X20 in a block, down to [`FLOOR`]. Setup2 takes the block turned about Z.
/// `Later` is in Setup2 with no path yet.
fn carried(deg: f64) -> (World, History) {
    let (w, mut h) = (crate::world::new_world(), History::default());
    let at = |s: f64, z: f64| Point3::new(s * SIZE[0] / 2.0, s * SIZE[1] / 2.0, z);
    h.execute(&w, ImportModel::from_mesh("part", cube(at(-1.0, 0.0), at(1.0, 1.0))));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: SIZE[0], dy: SIZE[1], dz: SIZE[2] }, Location::default()).expect("stock"));
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&w, AddTool::new(&w, "Mill", mill).expect("tool"));
    let slot = || {
        let mut p = seed_params(OpType::Slot.ordinal());
        if let OpParams::Slot { a, b, width, clearance_z, top_z, bottom_z, .. } = &mut p {
            (*a, *b, *width) = (Point2::new(-15.0, 0.0), Point2::new(15.0, 0.0), 10.0);
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(45.0), Height::fixed(SIZE[2]), Height::fixed(FLOOR));
        }
        p
    };
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    h.execute(&w, CreateOperation::new(&w, "Slot", "Mill", SrcRef::Stock, slot()).expect("slot"));
    h.execute(&w, GenerateOperation::new(&w, "Slot").expect("path"));
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    if deg != 0.0 {
        h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", [0.0, 0.0, deg]).expect("turn"));
    }
    h.execute(&w, CreateOperation::new(&w, "Later", "Mill", SrcRef::Stock, slot()).expect("later"));
    (w, h)
}

/// The grid ahead of `Later`. The plan says before the cut if there is one: an upright slot is ahead in each job here.
fn grid(w: &World) -> Result<Dexel, String> {
    let plan = prior_plan(w, "Later", Some("Setup2"), 3.0).expect("readable").expect("a program ahead");
    let grid = plan.simulate_upright_sure();
    assert_eq!(plan.has_upright_sure(), grid.is_ok());
    grid
}

/// One setup with no leaning operation ahead has its own sure grid, and this one is not asked for: a no is no fault to log.
#[test]
fn a_plan_of_one_setup_without_a_leaning_operation_says_that_it_has_no_such_grid() {
    let (w, mut h) = carried(0.0);
    h.execute(&w, crate::commands::ActivateSetup::new(&w, Some("Setup1")).expect("activate"));
    h.execute(&w, GenerateOperation::new(&w, "Slot").expect("path"));
    h.execute(&w, CreateOperation::new(&w, "Here", "Mill", SrcRef::Stock, seed_params(OpType::Face.ordinal())).expect("here"));
    let plan = prior_plan(&w, "Here", Some("Setup1"), 3.0).expect("readable").expect("a program ahead");
    assert!(plan.carried.is_empty() && !plan.has_upright_sure() && plan.simulate_upright_sure().is_err());
}

/// The grid holds the whole turned block, for a law reads what is beside it as air. A cell is lower than the block only where all
/// of it is in the slot, and there it has the floor of the slot.
#[test]
fn a_cell_is_lowered_only_where_the_turned_slot_takes_all_of_it() {
    for deg in [0.0_f64, 90.0, 180.0, 30.0, -47.0, 17.3] {
        let (w, _) = carried(deg);
        let dex = grid(&w).expect("a grid");
        let (s, c) = deg.to_radians().sin_cos();
        let (x1, y1) = (dex.x0 + dex.nx as f64 * dex.cell, dex.y0 + dex.ny as f64 * dex.cell);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, y)| (x * SIZE[0] / 2.0, y * SIZE[1] / 2.0)) {
            let (x, y) = (c * x - s * y, s * x + c * y);
            assert!(x >= dex.x0 - 1e-6 && x <= x1 + 1e-6 && y >= dex.y0 - 1e-6 && y <= y1 + 1e-6, "{deg} deg: the corner ({x:.3}, {y:.3}) is on the grid");
        }
        let mut low = 0.0;
        for k in 0..dex.nx * dex.ny {
            let z = dex.top_at(k);
            if (z - SIZE[2]).abs() < 1e-9 {
                continue;
            }
            assert!((z - FLOOR).abs() < 1e-6, "{deg} deg: Z{z}");
            low += dex.cell * dex.cell;
            let q = dex.center(k % dex.nx, k / dex.nx);
            for (dx, dy) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                let (x, y) = (q.x + dx * dex.cell, q.y + dy * dex.cell);
                let (u, v) = (c * x + s * y, c * y - s * x);
                assert!(v.abs() <= 5.0 + 1e-6 && u.abs() <= 20.0 + 1e-6, "{deg} deg: ({u:.3}, {v:.3}) is not in the slot");
            }
        }
        assert!(low > 200.0, "{deg} deg: the grid has {low:.1} mm2 of the slot");
    }
}

/// A folder with a second copy of the path, on the same block or with a slot at each copy, has no such grid.
#[test]
fn a_path_of_more_than_one_place_has_no_grid() {
    let (w, mut h) = carried(0.0);
    assert!(grid(&w).is_ok());
    let line = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 5.0 };
    for (name, active) in [("Slot", "Setup1"), ("Later", "Setup2")] {
        h.execute(&w, crate::commands::ActivateSetup::new(&w, Some(active)).expect("activate"));
        h.execute(&w, CreatePatternFolder::new(&w, &line, PatternOrder::ByTool, &[name.to_owned()]).expect("folder"));
        assert_eq!(grid(&w).is_ok(), name == "Slot", "{name}");
    }
}

/// A block that Setup2 declares over the stock that comes in, past a side of it or in its empty corners was cut by no earlier
/// setup, and the grid ends at that stock. One inside of it takes nothing away.
#[test]
fn a_declared_block_past_the_carried_stock_has_no_grid() {
    let [dx, dy, dz] = SIZE;
    for (deg, size, reads) in [(0.0, SIZE, true), (0.0, [dx - 10.0, dy, dz], true), (0.0, [dx + 10.0, dy, dz], false), (180.0, [dx, dy + 1.0, dz], false), (0.0, [dx, dy, dz + 1.0], false), (30.0, SIZE, false)] {
        let (w, mut h) = carried(deg);
        h.execute(&w, crate::commands::ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: size[0], dy: size[1], dz: size[2] }, Location::default()).expect("declared"));
        let grid = grid(&w).map(|d| d.stock_z);
        assert_eq!(grid.is_ok(), reads, "{deg} deg, {size:?}: {grid:?}");
    }
}

fn ahead(moves: Vec<Move>) -> Ahead {
    let (w, _) = carried(0.0);
    let mut plan = prior_plan(&w, "Later", Some("Setup2"), 3.0).expect("readable").expect("a program ahead");
    Ahead { moves, ..plan.ahead.remove(0) }
}

fn feed(from: [f64; 3], to: [f64; 3]) -> Move {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Move::new(MoveKind::Feed, p(from), p(to), Some(300.0))
}

/// The tool must stand upright after the turns, and each move of the operation must be upright.
#[test]
fn only_an_operation_that_stands_upright_counts() {
    let cut = feed([0.0, 0.0, 10.0], [20.0, 0.0, 10.0]);
    let upright = ahead(vec![cut]);
    let over = turn([180.0, 0.0, 0.0]);
    for (turns, counts) in [(vec![], true), (vec![turn([0.0, 0.0, 30.0])], true), (vec![over, over], true), (vec![over], false), (vec![turn([90.0, 0.0, 0.0])], false), (vec![turn([0.0, 0.01, 0.0])], false)] {
        assert_eq!(turned(&upright, &turns).is_some(), counts, "{turns:?}");
    }
    let out = turned(&upright, &[turn([0.0, 0.0, 90.0])]).expect("upright");
    let end = out.moves[0].to;
    assert!((end.x - 3.0).abs() < 1e-9 && (end.y - 18.0).abs() < 1e-9 && (end.z - 15.0).abs() < 1e-9, "{end:?}");
    // The pose of the rapid holds for the feed after it, which states none.
    let lean = Move { kind: MoveKind::Rapid, axis: Some([0.6, 0.0, 0.8]), ..cut };
    assert!(turned(&ahead(vec![lean, cut]), &[]).is_none(), "a pose that holds");
    assert!(turned(&ahead(vec![cut.with_rotary(10.0)]), &[]).is_none(), "a rotary move");
    assert!(turned(&ahead(vec![cut.with_axis([0.0, 0.0, 1.0])]), &[]).is_some(), "upright by its own word");
}

/// An arc keeps its way round and its centre. The noise of the turn makes a full circle of a speck with two ends almost at
/// one point, or a speck of a circle: these are left out.
#[test]
fn an_arc_is_turned_with_its_centre_or_left_out() {
    let quarter = feed([10.0, 0.0, 10.0], [0.0, 10.0, 10.0]).with_arc(Point2::new(0.0, 0.0), true);
    let side = feed([10.0, 0.0, 10.0], [0.0, 0.0, 0.0]).with_arc_in(Point2::new(0.0, 10.0), true, ArcPlane::Xz);
    let there = [turn([0.0, 0.0, 30.0])];
    let made = |moves: Vec<Move>| turned(&ahead(moves), &there).expect("upright").moves;
    let out = made(vec![quarter, side]);
    assert_eq!(out.len(), 2);
    let arc = out[0].arc.expect("an arc");
    let (r, angle) = arc.radius_sweep(out[0].from, out[0].to);
    assert!(arc.ccw && (r - 10.0).abs() < 1e-9 && (angle - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{r} {angle}");
    assert!((arc.center.x - 3.0).abs() < 1e-9 && (arc.center.y + 2.0).abs() < 1e-9);
    let sweep = |m: &Move| m.arc.expect("an arc").radius_sweep(m.from, m.to).1;
    let mut left_out = 0;
    for i in 0..720 {
        let a = (f64::from(i) * 0.5).to_radians();
        let (x, y) = (35.5 + 0.5 * a.cos(), 0.5 * a.sin() - 28.8);
        let speck = feed([x, y, 10.0], [x.next_up(), y.next_up(), 10.0]);
        let speck = Move { arc: Some(crate::cl::ArcMove::xy(Point2::new(35.5, -28.8), true)), ..speck };
        match made(vec![speck])[..] {
            [m] => assert!((sweep(&m) - sweep(&speck)).abs() < 1e-6, "{i}: {} of {}", sweep(&m), sweep(&speck)),
            _ => left_out += 1,
        }
    }
    assert!((1..720).contains(&left_out), "{left_out} specks are left out");
}
