//! Unit pins of the spiral morph (#3933, #4714): one revolution between
//! two rings, traced through the offsets between them, and the loop cut.

use super::{Band, Point2, densify, lap_from, nearest, revolution, revolution_through, stays_in_band, untangle};
use crate::{Loop, Region};

fn circle(r: f64, n: usize) -> Vec<Point2> {
    (0..n).map(|i| {
        let t = std::f64::consts::TAU * i as f64 / n as f64;
        Point2::new(r * t.cos(), r * t.sin())
    }).collect()
}

/// A revolution between two circles leaves the inner one at its seam,
/// grows by the gap in one turn, ends on the outer seam and stays in
/// the band.
#[test]
fn a_revolution_grows_from_one_ring_to_the_next_in_one_turn() {
    let (a, b) = (circle(5.0, 200), circle(6.0, 200));
    let rev = revolution(&lap_from(&a, 0), &lap_from(&b, 0));
    assert_eq!(rev.first().copied(), Some(a[0]));
    assert_eq!(rev.last().copied(), Some(b[0]));
    let radii: Vec<f64> = rev.iter().map(|p| p.x.hypot(p.y)).collect();
    assert!(radii.windows(2).all(|w| w[1] >= w[0] - 1e-9), "the radius grows along the turn");
    assert!(stays_in_band(&a, &b, &rev));
    // Through a vertex of the outer ring and out, and into the inner ring.
    let out = [Point2::new(5.5, 0.0), Point2::new(7.0, 0.0), Point2::new(5.9, 0.1)];
    assert!(!stays_in_band(&a, &b, &out), "a walk across the outer ring leaves the band");
    let into = [Point2::new(5.0, 0.0), Point2::new(4.0, 0.3), Point2::new(6.0, 0.0)];
    assert!(!stays_in_band(&a, &b, &into), "a walk into the inner ring leaves the band");
}

/// #4714: a level whose next level out has a thin arm that the level
/// lacks (a disc with a 0.4 mm arm off its axis). One straight step
/// from the foot on the disc to a far point of the arm cuts across the
/// arm's wall; traced through the offsets between the two levels, the
/// revolution stays in the band (it meets the arm only on the offsets
/// that hold it, and leaves the rest of it to the level out).
#[test]
fn a_revolution_traced_through_the_offsets_follows_a_thin_arm() {
    let disc: Vec<Point2> = circle(3.0, 96).into_iter().map(|p| Point2::new(p.x, p.y + 2.0)).collect();
    let arm = vec![Point2::new(0.0, 0.0), Point2::new(20.0, 0.0), Point2::new(20.0, 0.4), Point2::new(0.0, 0.4)];
    let center = Region::new(vec![Loop::new(disc).unwrap()]).unwrap().union(&Region::new(vec![Loop::new(arm).unwrap()]).unwrap()).unwrap();
    let band = Band { center: center.clone(), depths: vec![0.0, 1.0], ae: 1.0, fine: 0.1, ccw: true };
    let inner = densify(center.offset(-1.0).unwrap().loops()[0].points(), 0.1);
    let outer = densify(center.loops()[0].points(), 0.1);
    let kb = nearest(&outer, inner[0]);
    let to = lap_from(&outer, kb);
    assert!(!stays_in_band(&inner, &outer, &revolution(&lap_from(&inner, 0), &to)), "the straight steps leave the arm");
    let mut levels = vec![lap_from(&inner, 0)];
    levels.extend(band.between(1, 0, inner[0]).unwrap());
    assert_eq!(levels.len(), 8, "the offsets stand an eighth of the load width apart");
    let rev = revolution_through(&levels, &to, 1.0);
    assert_eq!((rev.first().copied(), rev.last().copied()), (Some(inner[0]), Some(outer[kb])));
    assert!(stays_in_band(&inner, &outer, &rev), "the traced revolution stays in the band");
}

/// A small loop of a walk is cut out at its crossing; a loop longer
/// than the bound stays.
#[test]
fn a_small_loop_is_cut_out_of_a_walk() {
    let p = Point2::new;
    let walk = vec![p(0.0, 0.0), p(2.0, 0.0), p(2.0, 0.3), p(1.5, -0.3), p(4.0, 0.0)];
    let cut = untangle(walk.clone(), 2.0);
    assert_eq!(cut.len(), 4, "{cut:?}");
    assert_eq!((cut[0], cut[3]), (walk[0], walk[4]), "the ends stay");
    assert!((cut[1].x - 1.75).abs() < 1e-9 && cut[1].y.abs() < 1e-9, "the walk runs through the crossing: {cut:?}");
    assert_eq!(untangle(walk.clone(), 0.5), walk, "a loop longer than the bound stays");
}
