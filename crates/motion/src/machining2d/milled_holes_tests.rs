//! #6483: arc coverage and depth of milled openings, using our own fixtures.

use super::milled_holes::opened;
use crate::cl::{ArcMove, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;

fn arc(from: Point3, to: Point3, centre: Point2) -> Move {
    Move {
        rotary: None,
        kind: MoveKind::Feed,
        from,
        to,
        feed: Some(300.0),
        arc: Some(ArcMove::xy(centre, true)),
        axis: None,
    }
}

/// A helix of half turns of radius `r` about (`cx`, 0), from Z 25 down
/// to `tip`, then one flat turn at `tip`; `halves` half turns go down.
fn helix(cx: f64, r: f64, tip: f64, halves: usize) -> Vec<Move> {
    let c = Point2::new(cx, 0.0);
    let at =
        |k: usize, z: f64| Point3::new(if k.is_multiple_of(2) { cx + r } else { cx - r }, 0.0, z);
    let step = (25.0 - tip) / halves as f64;
    let mut out: Vec<Move> = (0..halves)
        .map(|k| {
            arc(
                at(k, 25.0 - step * k as f64),
                at(k + 1, 25.0 - step * (k + 1) as f64),
                c,
            )
        })
        .collect();
    out.push(arc(at(halves, tip), at(halves + 1, tip), c));
    out.push(arc(at(halves + 1, tip), at(halves + 2, tip), c));
    out
}

#[test]
fn a_helix_reads_as_a_hole_of_its_radius_plus_the_cutter() {
    let holes = opened(&helix(0.0, 1.6, 5.0, 8), 3.0);
    assert_eq!(holes.len(), 1);
    assert!((holes[0].radius - 4.6).abs() < 1e-9, "{}", holes[0].radius);
    assert!(holes[0].at.x.abs() < 1e-9 && holes[0].at.y.abs() < 1e-9);
    assert!((holes[0].tip - 5.0).abs() < 1e-9, "{}", holes[0].tip);
}

#[test]
fn one_closed_circle_is_a_full_turn() {
    let p = Point3::new(1.6, 0.0, 5.0);
    let holes = opened(&[arc(p, p, Point2::new(0.0, 0.0))], 3.0);
    assert_eq!(holes.len(), 1);
    assert!((holes[0].radius - 4.6).abs() < 1e-9);
}

#[test]
fn a_part_circle_a_rapid_and_a_straight_cut_are_no_hole() {
    let half = arc(
        Point3::new(1.6, 0.0, 5.0),
        Point3::new(-1.6, 0.0, 5.0),
        Point2::new(0.0, 0.0),
    );
    let mut rapid = helix(0.0, 1.6, 5.0, 4);
    for m in &mut rapid {
        m.kind = MoveKind::Rapid;
    }
    let line = Move { arc: None, ..half };
    assert!(opened(&[half], 3.0).is_empty(), "half a turn");
    assert!(opened(&rapid, 3.0).is_empty(), "rapids cut nothing");
    assert!(opened(&[line], 3.0).is_empty(), "a straight cut");
}

#[test]
fn the_outermost_circle_must_be_whole_and_each_centre_is_its_own_hole() {
    // Inner full turns and an outer half turn: the outer rim is not whole.
    let mut m = helix(0.0, 1.0, 5.0, 4);
    m.push(arc(
        Point3::new(2.0, 0.0, 5.0),
        Point3::new(-2.0, 0.0, 5.0),
        Point2::new(0.0, 0.0),
    ));
    assert!(opened(&m, 3.0).is_empty());
    let mut two = helix(0.0, 1.6, 5.0, 4);
    two.extend(helix(10.0, 1.0, 7.0, 4));
    let holes = opened(&two, 3.0);
    assert_eq!(holes.len(), 2);
    assert!(
        (holes[1].at.x - 10.0).abs() < 1e-9
            && (holes[1].radius - 4.0).abs() < 1e-9
            && (holes[1].tip - 7.0).abs() < 1e-9
    );
}

#[test]
fn the_rim_needs_distinct_angles_even_across_the_zero_ray() {
    let c = Point2::new(0.0, 0.0);
    let at = |deg: f64| {
        let a = deg.to_radians();
        Point3::new(1.6 * a.cos(), 1.6 * a.sin(), 5.0)
    };
    let half = arc(at(60.0), at(-120.0), c);
    let other = arc(at(-120.0), at(60.0), c);
    let overlap = arc(at(90.0), at(-90.0), c);
    let reverse = Move {
        arc: Some(ArcMove::xy(c, false)),
        ..other
    };
    for duplicate in [half, overlap, reverse] {
        assert!(opened(&[half, duplicate], 3.0).is_empty());
    }
    for moves in [
        vec![other, half],
        vec![overlap, half, other],
        vec![reverse, other],
    ] {
        assert_eq!(opened(&moves, 3.0).len(), 1);
    }
}

#[test]
fn a_deeper_partial_lap_does_not_extend_a_complete_shallow_rim() {
    let mut moves = helix(0.0, 1.6, 14.0, 8);
    moves.push(arc(
        Point3::new(1.6, 0.0, 5.0),
        Point3::new(-1.6, 0.0, 5.0),
        Point2::new(0.0, 0.0),
    ));
    let rim = opened(&moves, 3.0);
    assert_eq!(rim.len(), 1);
    assert_eq!(rim[0].tip, 14.0);
}
