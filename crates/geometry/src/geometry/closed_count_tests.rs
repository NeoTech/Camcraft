//! Tests of `closed_count` (#9477). Provenance: our own rows. The tests of the
//! ways and of whole meshes are with their caller, `pick::winding::sheet` in app.

use super::Held;

/// The counts behind a wall, against each way to give its facets to a start or
/// an end of a body.
#[test]
fn the_counts_behind_a_wall_are_all_the_counts() {
    use std::collections::BTreeSet;
    for facets in [vec![1], vec![1, 1], vec![2, 1], vec![1, 3], vec![3, 1, 1], vec![2, 2, 3], vec![1, 2, 1, 4], vec![5, 1, 2, 2]] {
        let mut all = BTreeSet::from([0_usize]);
        let mut held = Held::NONE;
        for wall in facets {
            all = all.iter().flat_map(|k| (0..=wall.min(*k)).map(move |ends| k - ends + (wall - ends))).collect();
            held = held.past(wall);
            assert_eq!((held.lo..=held.hi).step_by(2).collect::<BTreeSet<_>>(), all);
        }
    }
}

/// Two facets `one_place` or less apart are one wall, also for a way with a smaller `tol`.
#[test]
fn facets_at_one_place_are_one_wall() {
    use super::{Point3, Triangle, held_along};
    let at = |z: f64| Triangle::new(Point3::new(-9.0, -9.0, z), Point3::new(9.0, -9.0, z), Point3::new(0.0, 9.0, z));
    let (o, up) = (Point3::ZERO, Point3::new(0.0, 0.0, 1.0));
    let read = |gap: f64| held_along([at(5.0), at(5.0 + gap)].iter(), o, up, 1e-4, 1e-3);
    assert_eq!(read(5e-4), Some(Held { lo: 2, hi: 2 }));
    assert_eq!(read(2e-3), Some(Held { lo: 0, hi: 2 }));
}
