//! Laws of the feed height of an entry (#8782): with the caller's proof of
//! the columns, an entry goes down in rapid to the gap above the proved
//! floor and feeds the rest; a rapid never ends inside the stock that is
//! left (after an earlier operation, with one side of the stock higher)
//! nor meets a jaw; without the proof the descent is fed from the
//! clearance height, as before.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::fixture::{FixtureBox, cylinder_hits_box};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use camcraft_pathkernel::entry::{Area, Entry, EntryChoice, EntryKind, Exit, Proof};
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::plan::{Cut, Plan, Step};
use camcraft_pathkernel::{PlanePoint, ToolShape, WorkPlane};

/// The clearance height and the stock top (the high side) of the job.
const CLEAR: f64 = 25.0;
const TOP: f64 = 6.0;
/// The radius of the tool assembly that the proof sweeps, and the gap.
const R: f64 = 4.0;
const GAP: f64 = 2.0;
/// The approach of each entry: 0.5 above the stock top, as `HELIX_AIR`.
const APPROACH_Z: f64 = TOP + 0.5;

/// What stands on the table, as boxes of material with their top Z. The
/// stock is X 0..100, Y 0..60: the left half has its top at Z 0, the right
/// half at Z 6 (one side higher); an earlier operation cleared the pocket
/// X 10..40, Y 10..50 down to Z -8, so the left half is a frame round it.
const STOCK: [([f64; 4], f64); 6] = [
    ([0.0, 0.0, 10.0, 60.0], 0.0),
    ([40.0, 0.0, 50.0, 60.0], 0.0),
    ([10.0, 0.0, 40.0, 10.0], 0.0),
    ([10.0, 50.0, 40.0, 60.0], 0.0),
    ([10.0, 10.0, 40.0, 50.0], -8.0),
    ([50.0, 0.0, 100.0, 60.0], TOP),
];

/// A jaw beside the stock at its left, taller than the stock.
fn jaw() -> FixtureBox {
    FixtureBox { min: Point3::new(-15.0, 0.0, -20.0), max: Point3::new(-1.0, 60.0, 9.0) }
}

/// The distance from `q` to the rectangle `[x0, y0, x1, y1]` (zero inside).
fn to_rect(q: Point2, r: [f64; 4]) -> f64 {
    let dx = (r[0] - q.x).max(q.x - r[2]).max(0.0);
    let dy = (r[1] - q.y).max(q.y - r[3]).max(0.0);
    dx.hypot(dy)
}

/// The caller's proof in this test: the highest top of each box that the
/// disc of radius `r` round `q` meets, the jaw included. Off the table (no
/// box under the disc) it proves nothing.
fn floor_at(q: Point2, r: f64) -> Option<f64> {
    let j = jaw();
    let boxes = STOCK.iter().copied().chain(std::iter::once(([j.min.x, j.min.y, j.max.x, j.max.y], j.max.z)));
    boxes.filter(|(b, _)| to_rect(q, *b) < r).map(|(_, top)| top).reduce(f64::max)
}

/// The independent reading of the material under the disc of `R` round
/// `q`: the stock tops at 4000 sample points of the disc (inside the
/// stock), not the boxes that the proof reads.
fn material_under(q: Point2) -> Option<f64> {
    let top = |x: f64, y: f64| -> Option<f64> {
        if !(0.0..=100.0).contains(&x) || !(0.0..=60.0).contains(&y) {
            return None;
        }
        Some(if (10.0..=40.0).contains(&x) && (10.0..=50.0).contains(&y) {
            -8.0
        } else if x < 50.0 {
            0.0
        } else {
            TOP
        })
    };
    let rings = (0..=40).flat_map(|i| (0..100).map(move |k| (R * f64::from(i) / 40.0, f64::from(k) * std::f64::consts::TAU / 100.0)));
    rings.filter_map(|(d, a)| top(q.x + d * a.cos(), q.y + d * a.sin())).reduce(f64::max)
}

fn pp(x: f64, y: f64, d: f64) -> PlanePoint {
    PlanePoint::new(Point2::new(x, y), d).unwrap()
}

/// One level at `level`: an air entry at `(x, y)` with its approach at
/// `APPROACH_Z`, a short cut on the level and the exit to the clearance.
fn plan_at(x: f64, y: f64, level: f64) -> Plan {
    plan_with(x, y, level, APPROACH_Z)
}

/// [`plan_at`] with the approach at `approach_z`.
fn plan_with(x: f64, y: f64, level: f64, approach_z: f64) -> Plan {
    let sq = vec![Point2::new(-50.0, -50.0), Point2::new(150.0, -50.0), Point2::new(150.0, 150.0), Point2::new(-50.0, 150.0)];
    let air = Area::new(Region::new(vec![Loop::new(sq).unwrap()]).unwrap()).unwrap();
    let choice = EntryChoice::new(EntryKind::Air, 1.0, vec![]).unwrap();
    let tool = ToolShape::disc(R, 0.0, true, 30.0).unwrap();
    let e = Entry::new(EntryKind::Air, vec![pp(x, y, approach_z - level)], vec![pp(x, y, 0.0)], Proof::InAir(air), &choice, tool).unwrap();
    let c = Curve::new(vec![pp(x, y, 0.0), pp(x + 1.0, y, 0.0)], None, false, 0, Family::Row).unwrap();
    let exit = Exit::new(None, CLEAR - level, TOP - level).unwrap();
    Plan::new(vec![Step::Entry(e), Step::Cut(Cut::new(c, None).unwrap()), Step::Exit(exit)]).unwrap()
}

fn heights() -> EmitHeights {
    EmitHeights::new(CLEAR, TOP).unwrap()
}

fn feeds() -> EmitFeeds {
    EmitFeeds::new(1000.0, 300.0, 500.0).unwrap()
}

fn emit_with(plan: &Plan, level: f64, floor: &dyn Fn(Point2, f64) -> Option<f64>) -> Vec<Move> {
    emit_over(plan, level, heights(), floor)
}

fn emit_over(plan: &Plan, level: f64, h: EmitHeights, floor: &dyn Fn(Point2, f64) -> Option<f64>) -> Vec<Move> {
    let cols = FreeColumns::new(floor, R, GAP).unwrap();
    let lv = [LevelPlan { plan, plane: WorkPlane::setup_xy(level).unwrap() }];
    emit_levels_proved(&lv, h, feeds(), &cols).unwrap().path.moves
}

fn emit_without(plan: &Plan, level: f64) -> Vec<Move> {
    emit_plan(plan, WorkPlane::setup_xy(level).unwrap(), heights(), feeds()).unwrap().path.moves
}

fn down_rapids(moves: &[Move]) -> Vec<&Move> {
    moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-9).collect()
}

/// The entries of the law: in the pocket of the earlier operation, on the
/// low and on the high side, across the step between them, and beside the
/// jaw; each on a level under its own material.
const ENTRIES: [(f64, f64, f64); 6] =
    [(25.0, 30.0, -10.0), (5.0, 30.0, -1.0), (75.0, 30.0, 4.0), (49.0, 30.0, -1.0), (4.0, 30.0, -1.0), (12.0, 12.0, -10.0)];

/// Law: each rapid ends above the material that is left under the tool,
/// by the gap when it goes down; no rapid meets the jaw; each down rapid
/// is straight down and is followed by a feed; and each entry goes down in
/// rapid (its column is proved), below the clearance height.
#[test]
fn a_rapid_never_ends_in_the_stock_that_is_left_nor_meets_a_jaw() {
    for (x, y, level) in ENTRIES {
        let plan = plan_at(x, y, level);
        let moves = emit_with(&plan, level, &floor_at);
        let downs = down_rapids(&moves);
        assert_eq!(downs.len(), 1, "({x}, {y}): one rapid down to the feed height");
        for (i, m) in moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid) {
            let under = material_under(Point2::new(m.to.x, m.to.y)).unwrap_or(f64::NEG_INFINITY);
            let need = if m.to.z < m.from.z { under + GAP } else { under };
            assert!(m.to.z >= need - 1e-9, "({x}, {y}) move {i}: a rapid ends at Z {} over material at Z {under}", m.to.z);
            let (lo, hi) = (m.from.z.min(m.to.z), m.from.z.max(m.to.z));
            let lateral = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            assert!(lateral < 1e-9 || lo >= CLEAR - 1e-9, "({x}, {y}) move {i}: a lateral rapid under the clearance height");
            assert!(lateral > 0.0 || !cylinder_hits_box(m.to.x, m.to.y, lo, hi, R, &jaw()), "({x}, {y}) move {i}: a rapid meets the jaw");
        }
        let d = downs[0];
        assert!(d.to.z < CLEAR - 1.0 && d.to.z >= APPROACH_Z - 1e-9, "({x}, {y}): the rapid stops between the clearance and the approach");
        let k = moves.iter().position(|m| std::ptr::eq(m, d)).unwrap();
        assert_ne!(moves[k + 1].kind, MoveKind::Rapid, "({x}, {y}): the way under the feed height is fed");
    }
}

/// The readings of the law: on the high side and across the step the rapid
/// stops 2 above the high top (Z 8); on the low side, beside the jaw (whose
/// top the tool does not reach over: a jaw under the disc would be cut at
/// depth too) and in the pocket of the earlier operation at the approach
/// (Z 6.5).
#[test]
fn the_feed_height_is_the_gap_above_the_highest_thing_under_the_tool() {
    for ((x, y, level), want) in ENTRIES.iter().zip([APPROACH_Z, APPROACH_Z, TOP + GAP, TOP + GAP, APPROACH_Z, APPROACH_Z]) {
        let moves = emit_with(&plan_at(*x, *y, *level), *level, &floor_at);
        assert!((down_rapids(&moves)[0].to.z - want).abs() < 1e-9, "({x}, {y}): the feed height is Z {want}");
    }
}

/// Law: without the proof, or where it proves nothing, the entry is fed
/// down from the clearance height, the same moves as before #8782.
#[test]
fn without_the_proof_the_descent_is_fed_from_the_clearance_height() {
    let none = |_: Point2, _: f64| None;
    let nan = |_: Point2, _: f64| Some(f64::NAN);
    let high = |_: Point2, _: f64| Some(CLEAR - GAP + 0.5);
    let off_table = (130.0, 30.0, -1.0);
    for (x, y, level) in ENTRIES.into_iter().chain([off_table]) {
        let plan = plan_at(x, y, level);
        let before = emit_without(&plan, level);
        assert!(down_rapids(&before).is_empty(), "no rapid down without the proof");
        let first_down = before.iter().find(|m| m.to.z < m.from.z).unwrap();
        assert_eq!((first_down.kind, first_down.from.z), (MoveKind::Plunge, CLEAR), "fed from the clearance height");
        let floors: [&dyn Fn(Point2, f64) -> Option<f64>; 3] = [&none, &nan, &high];
        for floor in floors {
            assert_eq!(emit_with(&plan, level, floor), before, "({x}, {y}): an unproved column is fed as before");
        }
    }
    let plan = plan_at(off_table.0, off_table.1, off_table.2);
    assert_eq!(emit_with(&plan, off_table.2, &floor_at), emit_without(&plan, off_table.2), "off the table nothing is proved");
}

/// Pin: a floor far under the entry stops the rapid at the entry's first
/// point, never under it.
#[test]
fn the_rapid_never_goes_under_the_first_point_of_the_entry() {
    let deep = |_: Point2, _: f64| Some(-100.0);
    let moves = emit_with(&plan_at(25.0, 30.0, -10.0), -10.0, &deep);
    assert!((down_rapids(&moves)[0].to.z - APPROACH_Z).abs() < 1e-9);
    assert!(moves.iter().all(|m| m.kind != MoveKind::Rapid || m.to.z >= APPROACH_Z - 1e-9));
}

/// Pin: a gap that is not a positive finite number is refused by name.
#[test]
fn a_bad_gap_is_refused_by_name() {
    for gap in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let r = FreeColumns::new(&floor_at, R, gap).err().map(|e| e.reason());
        assert_eq!(r, Some(BAD_FEED_GAP), "gap {gap}");
    }
}

/// Readings where the jaw and the pocket of the earlier operation decide
/// (#8823 pre-read): at (2, 30) the disc reaches over the jaw (top 9), and
/// the rapid stops at Z 11 with the cutter off the jaw (it stands for a
/// holder wider than the cutter). In the pocket, with the stock top
/// declared at the pocket floor (as a recipe whose top is a cut level) and
/// the approach under the low top, the floor -8 decides: Z -6.
#[test]
fn the_jaw_and_the_earlier_pocket_decide_where_they_are_under_the_tool() {
    let (x, y, level) = (2.0, 30.0, -1.0);
    let moves = emit_with(&plan_at(x, y, level), level, &floor_at);
    let d = down_rapids(&moves);
    assert!((d[0].to.z - (jaw().max.z + GAP)).abs() < 1e-9, "beside the jaw: Z {}", d[0].to.z);
    assert!(!cylinder_hits_box(x, y, d[0].to.z, CLEAR, R, &jaw()), "the rapid meets the jaw");
    let (x, y, level, approach_z) = (25.0, 30.0, -10.0, -7.0);
    let h = EmitHeights::new(CLEAR, -8.0).unwrap();
    let moves = emit_over(&plan_with(x, y, level, approach_z), level, h, &floor_at);
    let d = down_rapids(&moves);
    assert!((d[0].to.z - (-8.0 + GAP)).abs() < 1e-9, "in the pocket: Z {}", d[0].to.z);
}
