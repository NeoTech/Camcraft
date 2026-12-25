//! Edge laws of the feed height of an entry (#8782), from the pre-review of
//! #8823: the floor is read over the whole tool (a floor read at the point
//! is a wrong proof), the rapid never ends under the stock top (an entry
//! with no approach), the tolerance under the clearance height, the gap and
//! radius edges, an approach of two points over different floors, several
//! levels, and exact arcs first.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::fixture::{FixtureBox, cylinder_hits_box};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use camcraft_pathkernel::entry::{ArcChoice, Area, Entry, EntryChoice, EntryKind, EntryPlanner, EntryStage, Exit, Heights, MaterialChoice, Proof};
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::plan::{Cut, Plan, Step};
use camcraft_pathkernel::{Bounds, MaterialSide, PlanePoint, Positive, Selection, Stage, ToolShape, Verdict, WorkPlane, region};
use std::cell::Cell;
use std::f64::consts::PI;

const CLEAR: f64 = 25.0;
const GAP: f64 = 2.0;
const R: f64 = 4.0;

fn pp(x: f64, y: f64, d: f64) -> PlanePoint {
    PlanePoint::new(Point2::new(x, y), d).unwrap()
}
fn feeds() -> EmitFeeds {
    EmitFeeds::new(1000.0, 300.0, 500.0).unwrap()
}
fn big_air() -> Area {
    let sq = vec![Point2::new(-50.0, -50.0), Point2::new(150.0, -50.0), Point2::new(150.0, 150.0), Point2::new(-50.0, 150.0)];
    Area::new(Region::new(vec![Loop::new(sq).unwrap()]).unwrap()).unwrap()
}
fn tool() -> ToolShape {
    ToolShape::disc(R, 0.0, true, 30.0).unwrap()
}

/// The stock: X < 50 has its top at 0, with the pocket of an earlier
/// operation at X 10..40, Y 10..50 down to -8; X >= 50 has its top at 6.
fn stock_top(x: f64, y: f64) -> Option<f64> {
    if !(0.0..=100.0).contains(&x) || !(0.0..=60.0).contains(&y) {
        return None;
    }
    Some(if (10.0..=40.0).contains(&x) && (10.0..=50.0).contains(&y) { -8.0 } else if x < 50.0 { 0.0 } else { 6.0 })
}
/// The independent reading of the floor: the highest stock top over a
/// dense sampling of the disc of radius `r` round `q`.
fn disc_max(q: Point2, r: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for i in 0..=60 {
        for k in 0..180 {
            let (d, a) = (r * f64::from(i) / 60.0, f64::from(k) * PI / 90.0);
            if let Some(t) = stock_top(q.x + d * a.cos(), q.y + d * a.sin()) {
                best = Some(best.map_or(t, |b: f64| b.max(t)));
            }
        }
    }
    best
}

fn entry_plan(approach: Vec<PlanePoint>, descent: Vec<PlanePoint>, kind: EntryKind, level: f64, exit_z: f64) -> Plan {
    let choice = EntryChoice::new(kind, 1.0, vec![]).unwrap();
    let proof = if kind == EntryKind::Plunge { Proof::IntoMaterial { area: big_air(), angle_or_pitch: Positive::new(Stage::Entry, 1.0).unwrap() } } else { Proof::InAir(big_air()) };
    let last = *descent.last().unwrap();
    let e = Entry::new(kind, approach, descent, proof, &choice, tool()).unwrap();
    let c = Curve::new(vec![last, pp(last.at().x + 1.0, last.at().y, last.depth())], None, false, 0, Family::Row).unwrap();
    let exit = Exit::new(None, exit_z - level, 6.0 - level).unwrap();
    Plan::new(vec![Step::Entry(e), Step::Cut(Cut::new(c, None).unwrap()), Step::Exit(exit)]).unwrap()
}

/// The caller's floor of a column, as `FreeColumns::new` takes it.
type Floor<'a> = &'a dyn Fn(Point2, f64) -> Option<f64>;

fn run(plans: &[(Plan, f64)], top: f64, floor: Option<(Floor<'_>, f64)>) -> Vec<Move> {
    try_run(plans, top, floor).unwrap().path.moves
}

fn try_run(plans: &[(Plan, f64)], top: f64, floor: Option<(Floor<'_>, f64)>) -> Result<Emitted, EmitRefusal> {
    let lv: Vec<LevelPlan<'_>> = plans.iter().map(|(p, l)| LevelPlan { plan: p, plane: WorkPlane::setup_xy(*l).unwrap() }).collect();
    let h = EmitHeights::new(CLEAR, top).unwrap();
    match floor {
        Some((f, gap)) => emit_levels_proved(&lv, h, feeds(), &FreeColumns::new(f, R, gap).unwrap()),
        None => emit_levels(&lv, h, feeds()),
    }
}
fn downs(m: &[Move]) -> Vec<Move> {
    m.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-9).cloned().collect()
}

/// Pin (the trap that the radius argument guards): a floor that ignores
/// the radius and reads the stock at the point alone is a wrong proof. On
/// the step between the sides, with a declared top under the high side (as
/// a recipe whose top is its first cut level), the rapid ends 4 inside the
/// stock under the disc. The floor read over the disc of the radius that
/// the converter passes keeps it the gap above.
#[test]
fn a_floor_read_at_the_point_is_a_wrong_proof() {
    let (x, y, level) = (48.0, 30.0, -1.0);
    let plan = entry_plan(vec![pp(x, y, 0.5 - level)], vec![pp(x, y, 0.0)], EntryKind::Air, level, CLEAR);
    let under = disc_max(Point2::new(x, y), R).unwrap();
    let point = |q: Point2, _: f64| stock_top(q.x, q.y);
    let d = downs(&run(&[(plan.clone(), level)], 0.0, Some((&point, GAP))));
    assert!((d[0].to.z - (under - 4.0)).abs() < 1e-9, "the point read puts the rapid end 4 inside the stock: Z {}", d[0].to.z);
    let seen = Cell::new(0.0);
    let disc = |q: Point2, r: f64| {
        seen.set(r);
        disc_max(q, r)
    };
    let d = downs(&run(&[(plan, level)], 0.0, Some((&disc, GAP))));
    assert_eq!(seen.get(), R, "the floor is read over the cutter radius of the proof");
    assert!((d[0].to.z - (under + GAP)).abs() < 1e-9, "the disc floor: the rapid ends {} over {under}", d[0].to.z);
}

/// Law: a jaw that only the holder meets (cutter R4, holder R15 from 2
/// above the tip): with the holder's floor, neither cylinder meets it.
#[test]
fn the_holder_floor_keeps_the_holder_off_a_jaw() {
    let jaw = FixtureBox { min: Point3::new(-15.0, 0.0, -20.0), max: Point3::new(-1.0, 60.0, 9.0) };
    let (hr, stick) = (15.0, 2.0);
    let floor = |q: Point2, r: f64| -> Option<f64> {
        let dx = (jaw.min.x - q.x).max(q.x - jaw.max.x).max(0.0);
        let dy = (jaw.min.y - q.y).max(q.y - jaw.max.y).max(0.0);
        let holder = (dx.hypot(dy) < hr).then_some(jaw.max.z - stick);
        [disc_max(q, r), holder].into_iter().flatten().reduce(f64::max)
    };
    let (x, y, level) = (5.0, 30.0, -1.0);
    let plan = entry_plan(vec![pp(x, y, 6.5 - level)], vec![pp(x, y, 0.0)], EntryKind::Air, level, CLEAR);
    let d = downs(&run(&[(plan, level)], 6.0, Some((&floor, GAP))));
    assert_eq!(d.len(), 1);
    let end = d[0].to.z;
    assert!(!cylinder_hits_box(x, y, end, CLEAR, R, &jaw), "the cutter meets the jaw");
    assert!(!cylinder_hits_box(x, y, end + stick, CLEAR + 50.0, hr, &jaw), "the holder meets the jaw at rapid end {end}");
    assert!((end - (9.0 - stick + GAP)).abs() < 1e-9, "end {end}");
}

/// Pin (the `EMIT_TOL` margin): with the feed height at the clearance
/// height, within the tolerance under it, or above it, the moves are the
/// moves without the proof; just past the tolerance a rapid stop appears.
#[test]
fn a_feed_height_within_the_tolerance_of_the_clearance_adds_no_rapid() {
    let (x, y, level) = (25.0, 30.0, -10.0);
    let plan = entry_plan(vec![pp(x, y, 6.5 - level)], vec![pp(x, y, 0.0)], EntryKind::Air, level, CLEAR);
    let before = run(&[(plan.clone(), level)], 6.0, None);
    for fz in [CLEAR - GAP, CLEAR - GAP - 0.5e-5, CLEAR - GAP + 1.0] {
        let f = move |_: Point2, _: f64| Some(fz);
        assert_eq!(run(&[(plan.clone(), level)], 6.0, Some((&f, GAP))), before, "floor {fz}");
    }
    let f = |_: Point2, _: f64| Some(CLEAR - GAP - 2e-5);
    assert_eq!(downs(&run(&[(plan, level)], 6.0, Some((&f, GAP)))).len(), 1, "just past the tolerance a rapid stop appears");
}

/// Pins: a gap or a cutter radius that is not a positive finite number is
/// refused by name; the smallest positive ones are taken; a floor at either
/// infinity, or one whose sum with the gap overflows, proves nothing.
#[test]
fn the_edges_of_the_gap_the_radius_and_the_floor() {
    let f = |_: Point2, _: f64| Some(0.0);
    for g in [0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -f64::MIN_POSITIVE] {
        assert_eq!(FreeColumns::new(&f, R, g).err().map(|e| e.reason()), Some(BAD_FEED_GAP), "gap {g}");
    }
    for r in [0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(FreeColumns::new(&f, r, GAP).err().map(|e| e.reason()), Some(BAD_FOOTPRINT), "radius {r}");
    }
    assert!(FreeColumns::new(&f, R, f64::MIN_POSITIVE).is_ok());
    assert!(FreeColumns::new(&f, 5e-324, 5e-324).is_ok());
    let (x, y, level) = (25.0, 30.0, -10.0);
    let plan = entry_plan(vec![pp(x, y, 6.5 - level)], vec![pp(x, y, 0.0)], EntryKind::Air, level, CLEAR);
    let before = run(&[(plan.clone(), level)], 6.0, None);
    let pinf = |_: Point2, _: f64| Some(f64::INFINITY);
    let ninf = |_: Point2, _: f64| Some(f64::NEG_INFINITY);
    let huge = |_: Point2, _: f64| Some(f64::MAX);
    assert_eq!(run(&[(plan.clone(), level)], 6.0, Some((&pinf, GAP))), before);
    assert_eq!(run(&[(plan.clone(), level)], 6.0, Some((&ninf, GAP))), before);
    let blocked = try_run(&[(plan.clone(), level)], 6.0, Some((&huge, f64::MAX))).err().map(|e| e.reason());
    assert_eq!(blocked, Some(COLUMN_BLOCKED), "a floor of f64::MAX is above the tool: blocked");
    let high = |_: Point2, _: f64| Some(6.4);
    assert!(downs(&run(&[(plan, level)], 6.0, Some((&high, 5e-324))))[0].to.z >= 6.5 - 1e-12);
}

/// Pin (#8823 second pre-read SF1): after an exit above the clearance
/// height (Z 30), the rapid down stops the gap above the floor (26 + 2 =
/// Z 28), and the approach at Z 25.5, above the clearance height but under
/// the feed height, is fed, not a second rapid under the proved floor.
#[test]
fn over_a_proved_column_the_approach_under_the_feed_height_is_fed() {
    let floor = |q: Point2, _: f64| Some(if q.x < 50.0 { -8.0 } else { 26.0 });
    let first = (entry_plan(vec![pp(25.0, 30.0, 6.5 + 2.0)], vec![pp(25.0, 30.0, 0.0)], EntryKind::Air, -2.0, 30.0), -2.0);
    let second = (entry_plan(vec![pp(75.0, 30.0, 25.5 - 4.0)], vec![pp(75.0, 30.0, 0.0)], EntryKind::Air, 4.0, CLEAR), 4.0);
    let m = run(&[first, second], 6.0, Some((&floor, GAP)));
    let k = m.iter().rposition(|q| q.kind == MoveKind::Rapid && q.to.z < q.from.z - 1e-9).unwrap();
    assert_eq!((m[k].from.z, m[k].to.z), (30.0, 28.0), "the rapid down from the exit height to the feed height");
    assert_eq!((m[k + 1].kind, m[k + 1].to.z), (MoveKind::Plunge, 25.5), "the approach under the feed height is fed");
    let low = m.iter().filter(|q| q.kind == MoveKind::Rapid && q.to.x > 50.0 && q.to.z < q.from.z).map(|q| q.to.z).fold(f64::INFINITY, f64::min);
    assert!(low >= 28.0 - 1e-9, "no rapid down over the high column ends under the feed height: Z {low}");
}

/// Pin (#8823 second pre-read SF2): a proved floor above the height the
/// tool comes in at says that the column is blocked at the clearance
/// height; the entry is refused by name, not written as a lateral rapid
/// that touches. A floor exactly at that height is taken.
#[test]
fn a_floor_above_the_tool_is_refused_by_name() {
    let (x, y, level) = (25.0, 30.0, -10.0);
    let plan = entry_plan(vec![pp(x, y, 6.5 - level)], vec![pp(x, y, 0.0)], EntryKind::Air, level, CLEAR);
    let over = |_: Point2, _: f64| Some(CLEAR + 1.0);
    let r = try_run(&[(plan.clone(), level)], 6.0, Some((&over, GAP))).err().map(|e| e.reason());
    assert_eq!(r, Some(COLUMN_BLOCKED));
    let at = |_: Point2, _: f64| Some(CLEAR);
    assert!(try_run(&[(plan, level)], 6.0, Some((&at, GAP))).is_ok(), "a floor at the clearance height is not blocked");
}

/// Pin (#8823 pre-review S1): an entry with no approach, whose first point
/// is its first descent point deep in the pocket of the earlier operation.
/// The floor there is honest and deep, but the rapid stops at the stock
/// top, never under it; the rest of the way down is the fed descent.
#[test]
fn with_no_approach_the_rapid_stops_at_the_stock_top() {
    let (x, y, level) = (25.0, 30.0, -7.0);
    let plan = entry_plan(vec![], vec![pp(x, y, 0.0)], EntryKind::Air, level, CLEAR);
    let disc = |q: Point2, r: f64| disc_max(q, r);
    let m = run(&[(plan, level)], 6.0, Some((&disc, GAP)));
    let d = downs(&m);
    assert_eq!(d.len(), 1);
    assert!((d[0].to.z - 6.0).abs() < 1e-9, "the rapid stops at the stock top, not at Z {}", d[0].to.z);
    assert!(m.iter().filter(|q| q.kind == MoveKind::Rapid).all(|q| q.to.z >= 6.0 - 1e-9), "no rapid ends under the stock top");
    let k = m.iter().position(|q| q == &d[0]).unwrap();
    assert_eq!((m[k + 1].kind, m[k + 1].to.z), (MoveKind::Plunge, level), "fed from the stock top");
}

/// Pin: a plunge entry with no approach on the high side, its first point
/// inside the stock: the rapid stops the gap above the floor, then plunges.
#[test]
fn with_the_first_point_under_the_floor_the_rapid_stops_the_gap_above_it() {
    let (x, y, level) = (75.0, 30.0, 3.0);
    let plan = entry_plan(vec![], vec![pp(x, y, 0.0)], EntryKind::Plunge, level, CLEAR);
    let disc = |q: Point2, r: f64| disc_max(q, r);
    let m = run(&[(plan, level)], 6.0, Some((&disc, GAP)));
    let d = downs(&m);
    assert_eq!(d.len(), 1);
    assert!((d[0].to.z - 8.0).abs() < 1e-9, "the gap above the floor: {}", d[0].to.z);
    let k = m.iter().position(|q| q == &d[0]).unwrap();
    assert_eq!(m[k + 1].kind, MoveKind::Plunge);
}

/// Pin (#8823 pre-review N2): an approach of two points over different
/// floors. The rapid goes down over the first approach point and reads the
/// floor there, not under the last one: from the high side across to the
/// pocket it stops the gap above the high side (Z 8); the other way round
/// at the approach (Z 6.5).
#[test]
fn the_floor_is_read_under_the_first_approach_point() {
    let level = -7.0;
    let disc = |q: Point2, r: f64| disc_max(q, r);
    for ((x0, x1), want) in [((75.0, 25.0), 8.0), ((25.0, 75.0), 6.5)] {
        let approach = vec![pp(x0, 30.0, 6.5 - level), pp(x1, 30.0, 6.5 - level)];
        let plan = entry_plan(approach, vec![pp(x1, 30.0, 0.0)], EntryKind::Air, level, CLEAR);
        let m = run(&[(plan, level)], 6.0, Some((&disc, GAP)));
        let across = m.iter().find(|q| (q.to.x - x1).abs() < 1e-12 && (q.from.x - x0).abs() < 1e-12).unwrap();
        assert_eq!(across.kind, MoveKind::Feed, "the lateral approach move under the clearance height is fed");
        let d = downs(&m);
        assert_eq!(d.len(), 1);
        assert!((d[0].to.x - x0).abs() < 1e-12, "down over the first approach point");
        let under = disc_max(Point2::new(x0, 30.0), R).unwrap();
        assert!((d[0].to.z - want).abs() < 1e-9 && d[0].to.z >= under + GAP - 1e-9, "from X {x0}: rapid to Z {} over {under}", d[0].to.z);
    }
}

/// Law: several levels on both sides, in the pocket and on the step, with
/// exits above the clearance height: each entry goes down in rapid,
/// straight down, the gap above the material under the disc and at or
/// above its approach; each lateral rapid is at or above the clearance.
#[test]
fn over_several_levels_each_rapid_down_is_clear_of_the_stock() {
    let disc = |q: Point2, r: f64| disc_max(q, r);
    let spots = [(25.0, 30.0, -2.0), (25.0, 30.0, -6.0), (75.0, 30.0, 4.0), (48.0, 20.0, -1.0), (5.0, 5.0, -3.0)];
    let plans: Vec<(Plan, f64)> =
        spots.iter().map(|&(x, y, l)| (entry_plan(vec![pp(x, y, 6.5 - l)], vec![pp(x, y, 0.0)], EntryKind::Air, l, 30.0), l)).collect();
    let m = run(&plans, 6.0, Some((&disc, GAP)));
    let d = downs(&m);
    assert_eq!(d.len(), spots.len());
    for r in &d {
        let under = disc_max(Point2::new(r.to.x, r.to.y), R).unwrap_or(f64::NEG_INFINITY);
        assert!(r.to.z >= under + GAP - 1e-9 && r.to.z >= 6.5 - 1e-9, "rapid {:?} over {under}", r.to);
        assert!((r.from.x - r.to.x).abs() < 1e-12 && (r.from.y - r.to.y).abs() < 1e-12, "straight down");
    }
    for r in m.iter().filter(|r| r.kind == MoveKind::Rapid) {
        let lateral = (r.to.x - r.from.x).hypot(r.to.y - r.from.y);
        assert!(lateral < 1e-12 || r.from.z.min(r.to.z) >= CLEAR - 1e-9);
    }
}

/// Law: with exact arcs as the first moves (a helix entry from the entry
/// stage), the proof changes only the rapid down; every move from the
/// first arc on is the same as without it.
#[test]
fn with_arcs_first_only_the_rapid_down_changes() {
    let sq = |x0: f64, s: f64| {
        let pts = vec![Point2::new(x0, x0), Point2::new(x0 + s, x0), Point2::new(x0 + s, x0 + s), Point2::new(x0, x0 + s)];
        Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
    };
    let circle: Vec<Point2> = (0..720).map(|i| f64::from(i) * PI / 360.0).map(|a| Point2::new(25.0 * a.cos(), 25.0 * a.sin())).collect();
    let bounds = Bounds::new(Some(sq(-60.0, 120.0)), Region::empty(), 0.0, -10.0).unwrap();
    let sel = Selection::face(circle, vec![]).unwrap();
    let t = ToolShape::disc(4.0, 0.0, false, 20.0).unwrap();
    let r = region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-4.0).unwrap(), t, 0.2).unwrap();
    let stage = EntryStage::new(Heights::new(4.0, 0.3, 10.0).unwrap(), ArcChoice::new(5.0, 90.0).unwrap(), 0.001).unwrap();
    let choice = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(3.0)).unwrap());
    let cut = Cut::new(Curve::new(vec![pp(3.0, 0.0, 0.0), pp(3.0, 5.0, 0.0)], None, false, 0, Family::Row).unwrap(), None).unwrap();
    let s: &dyn EntryPlanner = &stage;
    let e = match s.entry(&cut, &r, &Region::empty(), &choice).unwrap() {
        Verdict::Done { out, .. } => out,
        other => panic!("{other:?}"),
    };
    assert!(!e.arcs().is_empty());
    let plan = Plan::new(vec![Step::Entry(e), Step::Cut(cut), Step::Exit(Exit::new(None, 14.0, 4.0).unwrap())]).unwrap();
    let lv = [LevelPlan { plan: &plan, plane: WorkPlane::setup_xy(-4.0).unwrap() }];
    let h = EmitHeights::new(10.0, 0.0).unwrap();
    let base = emit_levels(&lv, h, feeds()).unwrap().path.moves;
    for fz in [0.0, -100.0, 3.0] {
        let f = move |_: Point2, _: f64| Some(fz);
        let m = emit_levels_proved(&lv, h, feeds(), &FreeColumns::new(&f, R, GAP).unwrap()).unwrap().path.moves;
        let d = downs(&m);
        assert_eq!(d.len(), 1, "floor {fz}");
        assert!(d[0].to.z >= fz + GAP - 1e-9);
        let arcs_a: Vec<_> = base.iter().filter(|m| m.arc.is_some()).collect();
        let arcs_b: Vec<_> = m.iter().filter(|m| m.arc.is_some()).collect();
        assert_eq!(arcs_a, arcs_b, "the arcs are the same, floor {fz}");
        // Everything from the first arc on is the same as without the proof.
        let ia = base.iter().position(|m| m.arc.is_some()).unwrap();
        let ib = m.iter().position(|m| m.arc.is_some()).unwrap();
        assert_eq!(&base[ia..], &m[ib..]);
    }
}
