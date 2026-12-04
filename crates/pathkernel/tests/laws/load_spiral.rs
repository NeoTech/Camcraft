//! The #3933 pins: kernel Offset rings (constant engagement on the rings)
//! is one continuous spiral that ends in the wall ring. On the disc pocket,
//! a rectangle pocket and two lobes joined by a neck: the rings form one
//! cutting path per chain of nested levels with no link between rings but
//! the join onto the wall ring; the wall ring is the last cut, at the
//! finish offset; after the core the spiral reads within the load on round
//! walls, and each read above it (the core, a sharp corner) is named; the
//! kernel laws hold. Where the spiral cannot be made (an island), the
//! rings are cut one by one with a named fallback.

use camcraft_pathkernel::guide::Family;
use camcraft_pathkernel::link::Hop;
use camcraft_pathkernel::load::{FRESH_CUT, LoadControl, PLAN_TOL, Reach, SPIRAL_BREAK, SPIRAL_CORNER, SPIRAL_FALLBACK};
use camcraft_pathkernel::plan::Step;
use camcraft_pathkernel::{KernelRegion, MaterialSide, Point2, Refusal, Verdict};

use super::guide_kit::{pocket, rect};
use super::kit::{Case, Law, Run, assert_held, outside, planar, poly, poly_dist, run};
use super::l6_load::check_l6;
use super::load_stage::{Fixture, case, fixtures, kernel, notes, over};
use super::order_link::stock_box;
use super::registry::check_all;

/// A 30 x 20 rectangle pocket for a tool of radius 2: straight walls and
/// the sharp corners of offset rings.
fn rectangle(_m: MaterialSide) -> Result<KernelRegion, Refusal> {
    Ok(pocket(rect(-15.0, -10.0, 15.0, 10.0), vec![], 2.0))
}

/// The disc, the rectangle and the two lobes (the fixtures of K3 without
/// the island), each with the constant engagement of Offset rings.
fn spiral_cases() -> Vec<(Fixture, Case)> {
    let mut fx: Vec<Fixture> = fixtures().into_iter().filter(|f| f.name != "pocket with an island").collect();
    fx.push(Fixture { name: "rectangle pocket", region: rectangle, step: 1.0, load: 0.25, stock: stock_box() });
    fx.into_iter()
        .map(|f| {
            let c = case(&f, LoadControl::constant(f.load, Reach::Rings).unwrap());
            (f, c)
        })
        .collect()
}

/// The common pocket shapes of #4714 for a tool of radius 4, as the 2D
/// Pocket readings of #4713 (in the stock box): a T (bar 60 x 20, stem
/// 20 x 30), a kite 60 x 20 and a rectangle 60 x 30.
fn t_pocket(_m: MaterialSide) -> Result<KernelRegion, Refusal> {
    let p = |x: f64, y: f64| Point2::new(x - 30.0, y - 25.0);
    Ok(pocket(vec![p(0.0, 0.0), p(60.0, 0.0), p(60.0, 20.0), p(40.0, 20.0), p(40.0, 50.0), p(20.0, 50.0), p(20.0, 20.0), p(0.0, 20.0)], vec![], 4.0))
}

fn kite(_m: MaterialSide) -> Result<KernelRegion, Refusal> {
    let p = Point2::new;
    Ok(pocket(vec![p(-30.0, 0.0), p(-10.0, -10.0), p(30.0, 0.0), p(-10.0, 10.0)], vec![], 4.0))
}

fn long_rectangle(_m: MaterialSide) -> Result<KernelRegion, Refusal> {
    Ok(pocket(rect(-30.0, -15.0, 30.0, 15.0), vec![], 4.0))
}

/// The loads (ae/D) of the sweep: the usual stepovers, 0.1 to 0.5 of the
/// tool diameter. The two low loads make many levels: they are swept one
/// shape to a test, so that no test runs long in debug.
const LOADS: [f64; 7] = [0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5];
const LOW_LOADS: [f64; 2] = [0.1, 0.15];
type Shape = fn(MaterialSide) -> Result<KernelRegion, Refusal>;

fn fixture_region(name: &str) -> Shape {
    fixtures().into_iter().find(|f| f.name == name).map(|f| f.region).unwrap()
}

/// The shape `region` is one spiral (as `kind`) at each load of `loads`.
fn sweep(name: &str, region: Shape, kind: Spiral, loads: &[f64]) {
    for &load in loads {
        let name: &'static str = Box::leak(format!("{name} at load {load}").into_boxed_str());
        let f = Fixture { name, region, step: 2.0, load, stock: stock_box() };
        let c = case(&f, LoadControl::constant(load, Reach::Rings).unwrap());
        assert_one_spiral(&f, &c, kind);
    }
}

/// #4714: the T, the kite, the 60 x 30 rectangle, the disc and the two
/// lobes are one spiral that ends in the wall ring at each load of the
/// sweep, with no break, and the operation is complete. Before #4714 the
/// T broke at 0.1 to 0.5, the kite at 0.2 to 0.4 and the rectangle at 0.1,
/// 0.35 and 0.5 (read on the 2D Pocket of `camcraft-motion`).
#[test]
fn k3_common_pockets_are_one_spiral_at_each_load() {
    sweep("T pocket", t_pocket, Spiral::One, &LOADS);
    sweep("kite", kite, Spiral::One, &LOADS);
    sweep("kite", kite, Spiral::One, &LOW_LOADS);
    sweep("rectangle 60 x 30", long_rectangle, Spiral::One, &LOADS);
    sweep("disc pocket", fixture_region("disc pocket"), Spiral::One, &LOADS);
    sweep("two lobes and a neck", fixture_region("two lobes and a neck"), Spiral::Chains, &LOADS);
}

#[test]
fn k3_the_t_pocket_is_one_spiral_at_the_low_loads() {
    sweep("T pocket", t_pocket, Spiral::One, &LOW_LOADS);
}

#[test]
fn k3_the_long_rectangle_is_one_spiral_at_the_low_loads() {
    sweep("rectangle 60 x 30", long_rectangle, Spiral::One, &LOW_LOADS);
}

#[test]
fn k3_the_disc_is_one_spiral_at_the_low_loads() {
    sweep("disc pocket", fixture_region("disc pocket"), Spiral::One, &LOW_LOADS);
}

/// The two lobes make the most levels: one low load to a test.
#[test]
fn k3_two_lobes_are_a_spiral_each_at_the_load_0_1() {
    sweep("two lobes and a neck", fixture_region("two lobes and a neck"), Spiral::Chains, &LOW_LOADS[..1]);
}

#[test]
fn k3_two_lobes_are_a_spiral_each_at_the_load_0_15() {
    sweep("two lobes and a neck", fixture_region("two lobes and a neck"), Spiral::Chains, &LOW_LOADS[1..]);
}

fn load_fallbacks(r: &Run) -> Vec<&'static str> {
    match &r.controlled {
        Verdict::Done { fallbacks, .. } => fallbacks.iter().map(|f| f.used()).collect(),
        _ => vec![],
    }
}

/// The gaps and the notes of an incomplete verdict, or why it is refused.
fn unfinished(r: &Run) -> String {
    match &r.controlled {
        Verdict::Incomplete { gaps, notes, .. } => {
            let g: Vec<String> = gaps.list().iter().map(|g| format!("{:?} {:?}", g.at(), g.why())).collect();
            let n: Vec<&str> = notes.iter().map(|n| n.text()).collect();
            format!("incomplete: gaps {g:?}, notes {n:?}")
        }
        Verdict::Refused(why) => format!("refused: {why:?}"),
        Verdict::Done { .. } => "done".into(),
    }
}

fn near(a: Point2, b: Point2) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= 1e-6
}

#[test]
fn k3_offset_rings_are_one_spiral_that_ends_in_the_wall_ring() {
    for (f, c) in spiral_cases() {
        let one = f.name != "two lobes and a neck";
        assert_one_spiral(&f, &c, if one { Spiral::One } else { Spiral::Chains });
    }
}

/// What a spiral case asserts of its cuts before the wall ring.
#[derive(Clone, Copy, PartialEq)]
enum Spiral {
    /// A pocket of one chain of nested levels: exactly one spiral cut, and
    /// it ends on the seam of the wall ring.
    One,
    /// A spiral for each chain of levels (the two lobes and their joined
    /// level); the last one ends on the seam.
    Chains,
}

/// The spiral of the case `c` (fixture `f`): the operation is complete,
/// with no fallback and no break; the wall ring is the last cut, closed,
/// at the finish offset, the guide's own ring restarted; each other cut is
/// an open spiral cut (as `kind` says), each cut stays in the area, the
/// last spiral ends on the seam of the wall ring and the join onto it is a
/// stay-down link of no length, and each cut above the load is named (L6).
/// Each shape of the sweeps gets all these checks (#4801).
fn assert_one_spiral(f: &Fixture, c: &Case, kind: Spiral) {
    let r = run(&kernel(f.load), c, Default::default()).unwrap();
    assert!(r.controlled.postable(), "{}: the operation is complete: {}", f.name, unfinished(&r));
    assert!(load_fallbacks(&r).is_empty(), "{}: the spiral is made, no fallback: {:?}", f.name, notes(&r));
    assert!(!notes(&r).iter().any(|n| n.contains(SPIRAL_BREAK)), "{}: the spiral does not break: {:?}", f.name, notes(&r));
    let curves = r.controlled.out().unwrap().set().curves().to_vec();
    let (wall, spiral) = curves.split_last().unwrap();
    // The wall ring: the last cut, closed, at the finish offset (on the
    // edge of the cutter-centre area), the guide's own ring restarted.
    let center = planar(&r.region).unwrap().center().clone();
    assert!(wall.closed() && wall.family() == Family::Ring, "{}: the last cut is the wall ring", f.name);
    let guide = r.guide.out().unwrap().curves();
    assert!(guide.iter().any(|g| g.same_cut(wall)), "{}: the wall ring is a guide ring", f.name);
    let edge: Vec<Vec<Point2>> = center.loops().iter().map(|l| l.points().to_vec()).collect();
    assert!(poly(wall).iter().all(|q| edge.iter().any(|l| poly_dist(*q, l) <= 1e-6)), "{}: the wall ring is at the finish offset", f.name);
    // Each other cut is an open spiral; on a pocket of one chain of
    // nested levels there is exactly one.
    assert!(spiral.iter().all(|c| !c.closed()), "{}: the rings before the wall are open spiral cuts", f.name);
    if kind == Spiral::One {
        assert_eq!(spiral.len(), 1, "{}: one spiral from the core to the wall", f.name);
    }
    // Each cut stays in the cutter-centre area.
    for cv in &curves {
        assert!(poly(cv).iter().all(|q| outside(&center, *q) <= 1e-6), "{}: each cut stays in the area", f.name);
    }
    let end = spiral.last().unwrap().pts().last().unwrap().at();
    assert!(near(end, wall.pts()[0].at()), "{}: the spiral ends on the seam of the wall ring", f.name);
    // The plan: the join onto the wall ring is a stay-down link of no
    // length; no other link is between the rings of one chain.
    let steps = r.plan.steps();
    let cuts = steps.iter().filter(|s| matches!(s, Step::Cut(_))).count();
    assert_eq!(cuts, curves.len(), "{}: one cut for each curve", f.name);
    let last_link = steps.iter().rev().find_map(|s| if let Step::Link(h) = s { Some(h) } else { None }).unwrap();
    match last_link {
        Hop::Stay(p) => assert!(p.points().iter().all(|q| near(*q, end)), "{}: the wall join has no length: {:?}", f.name, p.points()),
        Hop::Lift(why) => panic!("{}: the wall join lifts: {why:?}", f.name),
    }
    eprintln!("{}: {} spiral cut(s) and the wall ring; {} plan steps", f.name, spiral.len(), steps.len());
    // L6: each cut above the load is named (a sharp corner, the core).
    assert_held(&check_l6(&Ok(r), c));
}

#[test]
fn k3_the_spiral_holds_the_load_after_its_core_and_names_each_cut_above_it() {
    for (f, c) in spiral_cases() {
        let r = run(&kernel(f.load), &c, Default::default()).unwrap();
        let cap = f.load * (1.0 + PLAN_TOL);
        let (hot, unnamed, worst) = over(&r, &c, cap);
        let ctl = r.controlled.out().unwrap();
        let reasons: Vec<&str> = ctl.over().iter().map(|o| o.reason()).collect();
        eprintln!("{}: {} records, {hot} hot reads on the walk ({unnamed} unnamed), worst {worst:.3}; {:?}", f.name, reasons.len(), notes(&r));
        assert_eq!(unnamed, 0, "{}: no unnamed cut above the limit", f.name);
        assert!(reasons.iter().all(|w| [FRESH_CUT, SPIRAL_CORNER].contains(w)), "{}: {reasons:?}", f.name);
        if f.name == "disc pocket" {
            // A round wall: only the core lap reads above the load.
            assert!(reasons.iter().all(|w| *w == FRESH_CUT), "{}: the spiral holds the load after the core: {reasons:?}", f.name);
        }
        assert_held(&check_l6(&Ok(r), &c));
    }
}

#[test]
fn k3_offset_rings_as_a_spiral_keep_the_kernel_laws() {
    for (f, c) in spiral_cases() {
        // L7 compares with a recorded output of the old planner: these
        // cases have none (the default stays the old planner). L2 compares
        // the two material sides: only the disc fixture makes both.
        let skip = |l: Law| l == Law::L7 || (l == Law::L2 && f.name != "disc pocket");
        for v in check_all(&kernel(f.load), &c).into_iter().filter(|v| !skip(v.law)) {
            assert!(v.held(), "{}: {v:?}", f.name);
        }
    }
}

#[test]
fn k3_an_island_cuts_the_rings_one_by_one_with_a_named_fallback() {
    let f = fixtures().into_iter().find(|f| f.name == "pocket with an island").unwrap();
    let c = case(&f, LoadControl::constant(f.load, Reach::Rings).unwrap());
    let r = run(&kernel(f.load), &c, Default::default()).unwrap();
    assert_eq!(load_fallbacks(&r), vec![SPIRAL_FALLBACK], "the island is named as a fallback");
    assert!(r.controlled.out().unwrap().set().curves().iter().all(|c| c.closed()), "the rings one by one");
    assert_held(&check_l6(&Ok(r), &c));
}


