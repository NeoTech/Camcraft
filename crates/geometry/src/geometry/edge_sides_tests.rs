//! Tests of `edge_sides` (#9687). Provenance: our own synthetic meshes. The tests of
//! whole meshes are with the caller, `pick::winding` in app.

use super::*;
use crate::geometry::cube;

const TOL: f64 = 1e-3;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn block(lo: Point3, hi: Point3) -> Vec<Triangle> {
    cube(lo, hi).facets.to_vec()
}

/// The facets on the edge X0..10 at Y0 Z0, each with its far corner.
fn on_edge(far: &[Point3]) -> Vec<Triangle> {
    far.iter().map(|far| Triangle::new(p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), *far)).collect()
}

fn is_crowded_edge(far: &[Point3]) -> bool {
    let edge = (key(p(0.0, 0.0, 0.0)), key(p(10.0, 0.0, 0.0)));
    !crowded_edges(&on_edge(far), &HashSet::from([edge]), TOL).is_empty()
}

#[test]
fn more_than_half_of_the_facets_on_one_side_is_too_many() {
    let (down, down_too, out, up) = (p(1.0, 0.0, -9.0), p(8.0, 0.0, -4.0), p(5.0, 9.0, 0.0), p(5.0, 0.0, 9.0));
    for (what, far, crowded) in [
        ("two blocks with one wall", vec![down, out, down, out], false),
        ("the two sides of a sheet and the wall and top of a block", vec![down, down, down_too, out], true),
        ("in another order", vec![out, down, down_too, down], true),
        ("with one more block over it", vec![down, down, down_too, out, out, up], false),
        ("with one more block beside it", vec![down, down, down_too, out, down, out, down, out], true),
        ("a block two times beside the sheet", vec![down, out, down, down, down_too, out], true),
    ] {
        assert_eq!(is_crowded_edge(&far), crowded, "{what}");
    }
}

/// The two walls of a sharp wedge are on one side of its edge. They are more than the
/// rounding apart at their ends, so there is a body between them.
#[test]
fn a_sharp_wedge_beside_a_block_is_a_body() {
    let (down, out) = (p(5.0, 0.0, -9.0), p(5.0, 20.0, 0.0));
    for (up, crowded) in [(0.02, false), (0.0011, false), (0.000_11, false), (0.000_09, true), (0.0, true)] {
        assert_eq!(is_crowded_edge(&[down, out, out, p(5.0, 20.0, up)]), crowded, "{up} mm thick");
    }
}

/// The corner of a low facet is off by the rounding of its file. At the height of a tall
/// facet that would be more than the tolerance, but the two are on one wall.
#[test]
fn a_low_and_a_tall_facet_on_one_wall_are_on_one_side() {
    let (low, tall, out) = (p(5.0, 0.000_04, -1.0), p(5.0, 0.0, -100.0), p(5.0, 9.0, 0.0));
    assert!(is_crowded_edge(&[low, tall, tall, out]));
    assert!(is_crowded_edge(&[low, low, tall, out]));
}

/// Each order of `far`.
fn orders(far: &[Point3]) -> Vec<Vec<Point3>> {
    if far.len() < 2 {
        return vec![far.to_vec()];
    }
    let first = |i: usize| {
        let mut rest = far.to_vec();
        let one = rest.remove(i);
        orders(&rest).into_iter().map(move |rest| [vec![one], rest].concat())
    };
    (0..far.len()).flat_map(first).collect()
}

/// A low facet is at one place with two tall ones that are not at one place with each
/// other: two tapers of 0.06 degrees on a block. The order of the facets changes nothing.
#[test]
fn a_low_facet_between_two_tapers_is_a_doubt_in_each_order() {
    let at = |y: f64, z: f64| p(5.0, y, z);
    let (low, tall, taper, down) = (at(0.1, 0.000_05), at(5.0, 0.0), at(5.0, 0.0049), at(0.0, -5.0));
    for (what, far, crowded) in [
        ("tapers", vec![low, low, tall, taper, down, down], false),
        ("tapers and one block", vec![low, tall, taper, down], false),
        ("one wall", vec![low, low, tall, tall, down, down], true),
    ] {
        for order in orders(&far) {
            assert_eq!(is_crowded_edge(&order), crowded, "{what}: {order:?}");
        }
    }
}

/// The limit of the facets on one edge: more of them say nothing.
#[test]
fn an_edge_with_very_many_facets_is_not_judged() {
    let down = p(5.0, 0.0, -9.0);
    assert!(is_crowded_edge(&[down; MOST_ON_EDGE]));
    assert!(!is_crowded_edge(&[down; MOST_ON_EDGE + 1]));
}

/// The side of a needle is only rounding, so it can be the partner of each facet.
#[test]
fn a_needle_is_a_partner_only() {
    let (down, out) = (p(5.0, 0.0, -9.0), p(5.0, 9.0, 0.0));
    let needle = p(5.0, 0.0, -0.0009);
    assert!(!is_crowded_edge(&[down, down, needle, out]));
    assert!(!is_crowded_edge(&[needle, needle, needle, out]));
    assert!(is_crowded_edge(&[down, down, down, needle]));
}

/// The parts have the order of the facets, so the answer is the same in each run. Each
/// facet is in one part.
#[test]
fn only_bodies_with_a_shared_edge_are_one_group() {
    let (one, east) = (block(p(0.0, 0.0, 0.0), p(5.0, 5.0, 5.0)), block(p(5.0, 0.0, 0.0), p(9.0, 5.0, 5.0)));
    let cover = block(p(-1.0, -1.0, 5.0), p(10.0, 6.0, 7.0));
    let far = |t: &Triangle| Triangle::new(p(t.a.x + 20.0, t.a.y, t.a.z), p(t.b.x + 20.0, t.b.y, t.b.z), p(t.c.x + 20.0, t.c.y, t.c.z));
    let pair = [one, east].concat();
    let pair_far: Vec<Triangle> = pair.iter().map(far).collect();
    let all = [cover.clone(), pair_far.clone(), pair.clone()].concat();
    let mut uses: HashMap<Edge, usize> = HashMap::new();
    for (edge, _) in all.iter().flat_map(edges_of) {
        *uses.entry(edge).or_default() += 1;
    }
    let busy = uses.into_iter().filter(|(_, n)| *n > 2).map(|(edge, _)| edge).collect();
    for _ in 0..8 {
        assert_eq!(linked(&all, &busy), [pair_far.clone(), pair.clone(), cover.clone()]);
    }
}
