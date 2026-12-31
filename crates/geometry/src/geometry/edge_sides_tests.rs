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

fn is_crowded(far: &[Point3]) -> bool {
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
        assert_eq!(is_crowded(&far), crowded, "{what}");
    }
}

/// The two walls of a sharp wedge are on one side of its edge. They are more than the
/// tolerance apart at their ends, so there is a body between them.
#[test]
fn a_sharp_wedge_beside_a_block_is_a_body() {
    let (down, out) = (p(5.0, 0.0, -9.0), p(5.0, 20.0, 0.0));
    for (up, crowded) in [(0.02, false), (0.0011, false), (0.0009, true), (0.0, true)] {
        assert_eq!(is_crowded(&[down, out, out, p(5.0, 20.0, up)]), crowded, "{up} mm thick");
    }
}

/// The corner of a low facet is off by the rounding of its file. At the height of a tall
/// facet that would be more than the tolerance, but the two are on one wall.
#[test]
fn a_low_and_a_tall_facet_on_one_wall_are_on_one_side() {
    let (low, tall, out) = (p(5.0, 0.0004, -1.0), p(5.0, 0.0, -100.0), p(5.0, 9.0, 0.0));
    assert!(is_crowded(&[low, tall, tall, out]));
    assert!(is_crowded(&[low, low, tall, out]));
}

/// The side of a needle is only rounding, so it can be the partner of each facet.
#[test]
fn a_needle_is_a_partner_only() {
    let (down, out) = (p(5.0, 0.0, -9.0), p(5.0, 9.0, 0.0));
    let needle = p(5.0, 0.0, -0.0009);
    assert!(!is_crowded(&[down, down, needle, out]));
    assert!(!is_crowded(&[needle, needle, needle, out]));
    assert!(is_crowded(&[down, down, down, needle]));
}

/// The groups have the order of the facets, so the answer is the same in each run.
#[test]
fn only_bodies_with_a_shared_edge_are_one_group() {
    let (one, east) = (block(p(0.0, 0.0, 0.0), p(5.0, 5.0, 5.0)), block(p(5.0, 0.0, 0.0), p(9.0, 5.0, 5.0)));
    let cover = block(p(-1.0, -1.0, 5.0), p(10.0, 6.0, 7.0));
    let far = |t: &Triangle| Triangle::new(p(t.a.x + 20.0, t.a.y, t.a.z), p(t.b.x + 20.0, t.b.y, t.b.z), p(t.c.x + 20.0, t.c.y, t.c.z));
    let pair = [one, east].concat();
    let pair_far: Vec<Triangle> = pair.iter().map(far).collect();
    let all = [cover, pair_far.clone(), pair.clone()].concat();
    let mut uses: HashMap<Edge, usize> = HashMap::new();
    for (edge, _) in all.iter().flat_map(edges_of) {
        *uses.entry(edge).or_default() += 1;
    }
    let busy = uses.into_iter().filter(|(_, n)| *n > 2).map(|(edge, _)| edge).collect();
    for _ in 0..8 {
        assert_eq!(linked(&all, &busy), [pair_far.clone(), pair.clone()]);
    }
}
