//! #10285: the arc fit has a largest radius, and a step back along a
//! straight is no arc. Three points on a slanted line, the middle one a
//! little past the end, gave an arc with a radius of 5e13 mm.
//!
//! Gate map: covers motion::machining2d (arcs, arc_sweep, arc_side).
//! Provenance: our own points; the radius of a chord and its bow is
//! elementary plane geometry.

use camcraft_motion::geo2d::Point2;
use camcraft_motion::machining2d::{ARC_FIT_TOL, Seg, fit_arcs, fit_arcs_sided};

/// Seven digits with three decimals: the largest radius the fit gives.
const LARGEST: f64 = 10_000.0;

fn p2(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// The radius of each arc of the fit, and the points where its pieces end.
fn read(pts: &[Point2], segs: &[Seg]) -> (Vec<f64>, Vec<Point2>) {
    let (mut radii, mut ends, mut at) = (Vec::new(), Vec::new(), pts[0]);
    for s in segs {
        match s {
            Seg::Line(qs) => ends.extend(qs),
            Seg::Arc { center, to, .. } => {
                radii.push((center.x - at.x).hypot(center.y - at.y));
                ends.push(*to);
            }
        }
        at = ends[ends.len() - 1];
    }
    (radii, ends)
}

#[test]
fn three_points_of_a_straight_with_a_step_back_are_lines() {
    let pts = [p2(1.173, 1.395), p2(2.419, 2.641), p2(2.409, 2.631)];
    for side in [None, Some(true), Some(false)] {
        let (radii, ends) = read(&pts, &fit_arcs_sided(&pts, ARC_FIT_TOL, side));
        assert_eq!(radii, [0.0; 0], "{side:?}");
        assert_eq!(ends, pts[1..], "{side:?}: the walk goes through its own points");
    }
}

/// Straights in many directions, on the grid of the path and on that of a
/// program, with steps back from under the tolerance to 0.2 mm. The old fit
/// gave a radius of 1e13 to 1e15 mm in some of them.
#[test]
fn no_step_back_on_a_straight_makes_an_arc() {
    let mut seen = 0;
    for grid in [1e3, 1e6] {
        let snap = |v: f64| (v * grid).round() / grid;
        for k in 0..4000 {
            let (x, y) = (snap(0.0137 * f64::from(k)), snap(0.0091 * f64::from(k) + 1.0));
            let (dx, dy) = [(1.0, 1.0), (1.0, -1.0), (1.0, 2.0), (-2.0, 1.0)][k as usize % 4];
            let long = snap(0.3 + 0.0007 * f64::from(k));
            let back = snap(0.006 + 0.000_05 * f64::from(k));
            let at = |s: f64| p2(x + dx * s, y + dy * s);
            let pts = [at(0.0), at(long), at(long - back), at(long + 1.0)];
            let (radii, ends) = read(&pts, &fit_arcs(&pts, ARC_FIT_TOL));
            assert_eq!(radii, [0.0; 0], "{pts:?}");
            assert_eq!(ends, pts[1..]);
            seen += 1;
        }
    }
    assert_eq!(seen, 8000);
}

/// A wall of radius `r`, 300 mm long, with chords of 0.8 of the tolerance.
fn wall(r: f64) -> Vec<Point2> {
    let step = 2.0 * (1.0 - 0.008 / r).acos();
    let n = (300.0 / (r * step)).ceil() as i32;
    (0..=n).map(|k| (f64::from(k) * step).sin_cos()).map(|(s, c)| p2(r * s, r - r * c)).collect()
}

#[test]
fn a_large_true_arc_stays_one_arc_and_a_larger_one_keeps_its_points() {
    for r in [1000.0, 3000.0, 0.99 * LARGEST] {
        let pts = wall(r);
        let (radii, ends) = read(&pts, &fit_arcs(&pts, ARC_FIT_TOL));
        assert_eq!((radii.len(), ends.len()), (1, 1), "R{r}");
        assert!((radii[0] - r).abs() < 0.001 * r, "R{r}: {}", radii[0]);
    }
    for r in [1.01 * LARGEST, 50_000.0, 1e9] {
        let pts = wall(r);
        let (radii, ends) = read(&pts, &fit_arcs(&pts, ARC_FIT_TOL));
        assert_eq!(radii, [0.0; 0], "R{r}");
        assert_eq!(ends, pts[1..], "R{r}: each point of the wall is on the path");
    }
}
