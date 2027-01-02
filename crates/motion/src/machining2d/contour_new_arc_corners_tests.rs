//! Pins for the corners of the wall beside a new arc (#8738).
//! Provenance: our own test geometry; no vendor material.

use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::Point3;

/// The tool: 10 mm.
const R: f64 = 5.0;

fn params(tolerance: f64) -> ContourParams {
    ContourParams { tool_diameter: 2.0 * R, ..super::super::tests::params(tolerance) }
}

/// A corner at (0, 0) of two walls of a hole that turn 5 degrees, the tool below it: five
/// lines of a blend R5, and an arc with the radius `r` over all of them.
fn blended(r: f64) -> (Move, Vec<Move>) {
    let half = 2.5_f64.to_radians();
    let at = |r: f64, a: f64| (r * a.sin(), r * a.cos());
    let mid = -(R + 5.0) / half.cos();
    let pts: Vec<Point3> = (0..=5)
        .map(|k| at(5.0, half * (0.4 * f64::from(k) - 1.0)))
        .map(|(x, y)| Point3::new(x, mid + y, 0.0))
        .collect();
    let mut b = PathBuilder::new(pts[0]);
    pts[1..].iter().for_each(|&q| b.push(MoveKind::Feed, q, Some(500.0)));
    let lines = b.moves().to_vec();
    let mut b = PathBuilder::new(pts[0]);
    b.push_arc(MoveKind::Feed, pts[5], Some(500.0), Point2::new(0.0, pts[0].y - (r * r - pts[0].x * pts[0].x).sqrt()), false);
    (b.moves()[0], lines)
}

#[test]
fn an_arc_in_a_corner_leaves_the_tolerance_or_what_the_lines_leave() {
    let corner = [Point2::new(0.0, 0.0)];
    let (wide, lines) = blended(9.6258);
    // The lines leave 0.0097 mm in the corner, and the arc 0.0118 mm.
    let left = |d: f64| ((d - R) * 1e4).round();
    assert_eq!((left(to_arc(corner[0], &wide)), left(to_line(corner[0], &lines[2]))), (118.0, 97.0));
    for (tolerance, more) in [(0.005, true), (0.011, true), (0.012, false)] {
        assert_eq!(leaves_more(&corner, &wide, &lines, &params(tolerance)), more, "tolerance {tolerance}");
    }
    // The arc of the blend itself leaves no more than its lines.
    let (own, lines) = blended(5.0);
    assert!(!leaves_more(&corner, &own, &lines, &params(0.005)));
    // No corner, and a corner that is not of this cut.
    assert!(!leaves_more(&[], &wide, &lines, &params(0.005)));
    assert!(!leaves_more(&[Point2::new(0.0, 5.1)], &wide, &lines, &params(0.005)));
}

#[test]
fn past_the_end_of_an_arc_its_end_is_the_nearest() {
    let (arc, _) = blended(5.0);
    let (a, c) = (xy(arc.from), arc.arc.expect("an arc").center);
    // Level with the center, a quarter turn before the start: the circle is 1 mm away.
    let w = Point2::new(c.x - 6.0, c.y);
    assert!((to_arc(w, &arc) - dist(w, a)).abs() < 1e-12);
    assert!(dist(w, a) > 7.0);
}
