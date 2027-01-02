//! #8210 part 2: Rotary Flow with a bull nose on an oval bar. Each Flow pass
//! turns, and the check read a false `Gouge` there on the corner of two bull
//! noses at a tolerance of 0.005 mm (#8168: corner 2.7 on 6 mm, corner 0.32 on
//! 4 mm). Since #8190 it reads the corner at its true depth: the programs of
//! these two cutters are judged clean, and a cut past the tolerance is still a
//! `Gouge`. A bull nose whose flute ends inside its corner keeps the old
//! reading, so it is refused by name, as on Rotary Guided.
//!
//! Provenance: our own fixture (an ellipse of 60 sides along X).

use super::*;
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::verify::{verify, Cutter, Mode, VerifyContext};

const TOL: f64 = 0.005;
const SIDES: usize = 60;

/// An oval bar along X from 0 to 9, `grow` larger along each radius.
fn oval_bar([a, b]: [f64; 2], grow: f64) -> Vec<Triangle> {
    let at = |x: f64, k: usize| {
        let t = TAU * (k % SIDES) as f64 / SIDES as f64;
        let (y, z) = (a * t.cos(), b * t.sin());
        let s = 1.0 + grow / y.hypot(z);
        Point3::new(x, y * s, z * s)
    };
    let mut f = Vec::new();
    for k in 0..SIDES {
        f.push(Triangle::new(at(0.0, k), at(0.0, k + 1), at(9.0, k + 1)));
        f.push(Triangle::new(at(0.0, k), at(9.0, k + 1), at(9.0, k)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), at(0.0, k + 1), at(0.0, k)));
        f.push(Triangle::new(Point3::new(9.0, 0.0, 0.0), at(9.0, k), at(9.0, k + 1)));
    }
    f
}

fn bull(diameter: f64, corner_r: f64) -> Tool {
    let mut t = half("BB-0600-R1");
    (t.diameter, t.corner_r, t.shank_d, t.flute_len) = (diameter, corner_r, diameter, 10.0);
    t
}

fn fine() -> OpParams {
    let mut op = flow();
    if let OpParams::RotaryFlow { tolerance, .. } = &mut op {
        *tolerance = TOL;
    }
    op
}

/// The feed moves whose pose turns by more than a micro-radian.
fn turning_feeds(c: &Toolpath) -> Vec<usize> {
    let m = &c.path.moves;
    let turns = |i: usize| match (m[i - 1].axis, m[i].axis) {
        (Some(a), Some(b)) => (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos() > 1e-6,
        _ => false,
    };
    (1..m.len()).filter(|&i| m[i].kind == MoveKind::Feed && turns(i)).collect()
}

/// The gouges that the check reads in the program against `facets`, with the
/// real cutter at the tolerance of the operation.
fn gouges(c: &Toolpath, tool: &Tool, facets: &[Triangle]) -> Vec<usize> {
    let h = 50.0;
    let square = Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]);
    let region = square.and_then(|l| Region::new(vec![l])).expect("region");
    let geom = tool.geom();
    let cx = VerifyContext {
        region: &region,
        model: Some(facets),
        tool: &geom,
        mode: Mode::Rotary,
        stock_top_z: 6.0,
        clearance_z: 15.0,
        gouge_tol: TOL,
        z_tol: 1e-6,
        finish_tol: Some(TOL),
        cutter: Some(Cutter::of(tool)),
        ..Default::default()
    };
    verify(&c.path, &cx).iter().filter_map(|w| if let Warning::Gouge { at } = w { Some(*at) } else { None }).collect()
}

/// With the reading of before #8190 each program here has a `Gouge`. Now the
/// program of a bull nose on `oval` is judged clean, and the same program
/// on a bar that is 1.5 tolerances larger is a gouge on a pass that turns.
fn clean_and_a_real_cut_is_a_gouge(diameter: f64, corner_r: f64, oval: [f64; 2]) {
    let (tool, name) = (bull(diameter, corner_r), "OVAL-BULL");
    let c = run_with(name, tool.clone(), fine(), oval_bar(oval, 0.0)).unwrap_or_else(|e| panic!("generates: {e}"));
    judged_clean_and_held(&c, name);
    let turning = turning_feeds(&c);
    assert!(turning.len() > 100, "the passes turn: {}", turning.len());
    assert_eq!(gouges(&c, &tool, &oval_bar(oval, 0.0)), [0usize; 0], "the same reading as the operation");
    let deep = gouges(&c, &tool, &oval_bar(oval, 1.5 * TOL));
    assert!(deep.iter().any(|i| turning.contains(i)), "a cut 1.5 tolerances deep on a pass that turns: {deep:?}");
}

#[test]
fn a_corner_of_2_7_on_6_mm_is_judged_at_its_true_depth() {
    clean_and_a_real_cut_is_a_gouge(6.0, 2.7, [3.5, 2.5]);
}

#[test]
fn a_corner_of_0_32_on_4_mm_is_judged_at_its_true_depth() {
    clean_and_a_real_cut_is_a_gouge(4.0, 0.32, [7.0, 5.0]);
}

#[test]
fn a_bull_nose_whose_flute_ends_inside_its_corner_is_refused_by_name() {
    let mut t = bull(6.0, 2.7);
    t.flute_len = 1.35;
    let e = run_with("SHORT-BULL", t, fine(), oval_bar([3.5, 2.5], 0.0)).map(|c| c.path.moves.len()).expect_err("refused");
    assert!(e.contains("Rotary Flow with a bull-nose tool ('SHORT-BULL') whose flute length 1.350 is shorter than its corner radius 2.700"), "{e}");
}
