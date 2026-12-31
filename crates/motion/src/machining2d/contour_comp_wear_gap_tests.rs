//! Unit tests for `contour_comp_wear_gap` and `contour_comp_wear_bvh` (#9911):
//! inward and outward sharp-corner step bounds and BVH scaling on dense outlines.
//! Provenance: synthetic 2D geometry fixtures.

use super::*;
use crate::geo2d::Loop;

fn wide_square(half: f64) -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(-half, -half),
        Point2::new(half, -half),
        Point2::new(half, half),
        Point2::new(-half, half),
    ]).unwrap()]).unwrap()
}

fn line(a: (f64, f64), b: (f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, -1.0), Point3::new(b.0, b.1, -1.0), Some(500.0))
}

#[test]
fn inward_and_outward_corner_steps_bound_wear_path_gap_limit() {
    // Wide-air region (> 35 mm from all test moves) ensures wall clearance
    // never shadows the sharp-corner step bounds (kills gap.rs inward & outward mutations).
    let air = wide_square(50.0);
    let bound = WallBound::Closed { center: &air, inside: true, tol: 0.005 };

    // Climb = true, two +90 deg inward turns around a 0.40 mm straight step:
    // pos_den = tan(45 deg) + tan(45 deg) = 2.0 -> limit = 0.40 / 2.0 = 0.200 mm.
    let inward = [
        line((-10.0, -2.0), (-10.0, 0.0)),
        line((-10.0, 0.0), (0.0, 0.0)),
        line((0.0, 0.0), (0.0, 0.40)),
        line((0.0, 0.40), (-10.0, 0.40)),
        line((-10.0, 0.40), (-10.0, 2.40)),
    ];
    let lim_in = wear_path_gap_limit(&inward, (false, false), true, 1.0, bound);
    assert!((0.198..=0.202).contains(&lim_in), "inward 0.40 mm step must bound limit to 0.200 mm, got {lim_in}");

    // Climb = true, two -90 deg outward turns around a 0.40 mm straight step:
    // neg_den = tan(45 deg) + tan(45 deg) = 2.0 -> limit = 0.40 / 2.0 = 0.200 mm.
    let bound_out = WallBound::Closed { center: &air, inside: true, tol: 0.005 };
    let outward = [
        line((-10.0, 2.0), (-10.0, 0.0)),
        line((-10.0, 0.0), (0.0, 0.0)),
        line((0.0, 0.0), (0.0, -0.40)),
        line((0.0, -0.40), (-10.0, -0.40)),
        line((-10.0, -0.40), (-10.0, -2.40)),
    ];
    let lim_out = wear_path_gap_limit(&outward, (false, false), true, 1.0, bound_out);
    assert!((0.198..=0.202).contains(&lim_out), "outward 0.40 mm step must bound limit to 0.200 mm, got {lim_out}");
}

#[test]
fn bvh_wear_limit_scales_on_dense_outline_and_finds_exact_gap() {
    // Two 1000-edge circles (R = 20 mm) separated by a 0.50 mm air gap between center loops
    // -> 2000 BVH wall edges and a 1000-move span; exact opposing-wall bound is 0.250 mm.
    let circle_loop = |cx: f64, n: usize| {
        let pts = (0..n)
            .map(|i| {
                let a = TAU * (i as f64) / (n as f64);
                Point2::new(cx + 20.0 * a.cos(), 20.0 * a.sin())
            })
            .collect();
        Loop::new(pts).unwrap()
    };
    let center = Region::new(vec![circle_loop(0.0, 1000), circle_loop(40.5, 1000)]).unwrap();
    // Build a 1000-move CW (climb outside) walk around the left circle plus G41/G40 straights at X = -20.
    let n = 1000usize;
    let pt = |i: usize| {
        let a = PI - TAU * (i as f64) / (n as f64);
        (20.0 * a.cos(), 20.0 * a.sin())
    };
    let mut prog = Vec::with_capacity(n + 2);
    prog.push(line((-23.0, 0.0), pt(0)));
    for i in 0..n {
        prog.push(line(pt(i), pt(i + 1)));
    }
    prog.push(line(pt(n), (-23.0, 0.0)));
    let lim = wear_path_gap_limit(
        &prog,
        (false, false),
        true,
        1.0,
        WallBound::Closed { center: &center, inside: false, tol: 0.002 },
    );
    assert!((0.245..=0.255).contains(&lim), "2000-edge BVH must find 0.250 mm gap, got {lim}");
}
