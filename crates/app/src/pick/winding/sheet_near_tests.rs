//! Tests of `sheet`: walls that are close together, but not at one place (#9477), and
//! thin bodies.
//! Provenance: our own synthetic meshes.

use super::{TOL, block, in_each_pose, turned};
use crate::geometry::{Point3, Triangle};
use crate::pick::winding::open_at;

fn free(facets: &[Triangle]) -> bool {
    super::super::free_on_both_sides(facets.to_vec(), TOL).is_some()
}

/// A plate that is thicker than the tolerance, with the wall of a block between
/// its two walls: they are not at one place.
#[test]
fn a_thin_plate_about_a_wall_is_closed() {
    let blocks = [block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]), block([20.0, 0.0, -10.0], [30.0, 20.0, 0.0])].concat();
    for (below, above) in [(0.000_55, 0.000_55), (0.000_75, 0.000_75), (0.000_95, 0.000_95), (0.000_3, 0.000_9), (0.000_9, 0.000_3)] {
        let plate = block([-5.0, -5.0, -below], [35.0, 25.0, above]);
        let facets = [blocks.clone(), plate].concat();
        assert!(!free(&facets), "{below} below, {above} above");
        in_each_pose(&format!("{below} below, {above} above"), &facets, false);
    }
}

/// Thick blocks with gaps over the wall that are about as small as the tolerance.
/// The place beside the wall is not between the facets at the start.
#[test]
fn thick_blocks_with_gaps_of_the_tolerance_are_closed() {
    for (low, high) in [(0.000_99, 0.001_05), (0.000_6, 0.001_05), (0.000_8, 0.001_5), (0.000_99, 0.001_9), (0.000_5, 0.001_01)] {
        let facets = [
            block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]),
            block([1.0, 1.0, low], [19.0, 19.0, 10.0]),
            block([1.0, 1.0, low], [18.0, 18.0, 12.0]),
            block([-5.0, -5.0, high], [25.0, 25.0, 15.0]),
        ]
        .concat();
        assert!(!free(&facets), "gaps {low} and {high}");
        in_each_pose(&format!("gaps {low} and {high}"), &facets, false);
    }
}

/// The place beside the wall is behind the last facet of the start, not at half of
/// the way to the next facet. Here that half is in the gap of 0.00099 mm: no body is
/// there, but the four walls at the end of the gap are walls of the start.
#[test]
fn the_place_beside_a_wall_is_behind_all_facets_at_the_start() {
    let on = |low: f64, wide: f64, top: f64| block([-wide, -wide, low], [20.0 + wide, 20.0 + wide, top]);
    let facets = [
        block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]),
        on(0.000_99, 1.0, 10.0),
        on(0.000_99, 2.0, 11.0),
        on(0.000_99, 3.0, 12.0),
        on(0.000_99, 4.0, 13.0),
        on(0.001_6, 5.0, 14.0),
    ]
    .concat();
    assert!(!free(&facets));
    in_each_pose("four walls 0.00099 mm over the wall", &facets, false);
}

/// A closed body with the outline `xz`, from Y0 to Y10.
fn bar(xz: &[[f64; 2]]) -> Vec<Triangle> {
    let p = |[x, z]: [f64; 2], y: f64| Point3::new(x, y, z);
    let mut out = Vec::new();
    for (i, a) in xz.iter().enumerate() {
        let b = xz[(i + 1) % xz.len()];
        out.push(Triangle::new(p(*a, 0.0), p(b, 0.0), p(b, 10.0)));
        out.push(Triangle::new(p(*a, 0.0), p(b, 10.0), p(*a, 10.0)));
    }
    for y in [0.0, 10.0] {
        out.extend((1..xz.len() - 1).map(|i| Triangle::new(p(xz[0], y), p(xz[i], y), p(xz[i + 1], y))));
    }
    out
}

/// Bodies that are thin, but thicker than the tolerance at the places that are asked.
#[test]
fn thin_closed_bodies_are_closed() {
    for thick in [0.0011, 0.002, 0.01, 0.1] {
        let plate = block([0.0; 3], [20.0, 20.0, thick]);
        let on = block([0.0, 0.0, thick], [20.0, 20.0, 10.0]);
        assert_eq!(super::super::free_on_both_sides([plate.clone(), turned(&plate)].concat(), TOL), None, "{thick}, two times");
        assert_eq!(super::super::free_on_both_sides([plate, on].concat(), TOL), None, "{thick}, under a block");
    }
    for degrees in [0.5_f64, 1.0, 5.0] {
        let wedge = bar(&[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0 * degrees.to_radians().tan()]]);
        in_each_pose(&format!("wedge of {degrees} degrees"), &[wedge.clone(), wedge].concat(), false);
    }
}

/// The exception in the module text: strips of 0.05 mm at the edge of a wedge of
/// 1 degree are less than the tolerance apart. The job is held, not posted.
#[test]
fn a_wedge_with_strips_thinner_than_the_tolerance_reads_as_open() {
    let wedge = |degrees: f64| {
        let up = |x: f64| x * degrees.to_radians().tan();
        bar(&[[0.0, 0.0], [0.05, 0.0], [20.0, 0.0], [20.0, up(20.0)], [0.05, up(0.05)]])
    };
    in_each_pose("5 degrees", &[wedge(5.0), wedge(5.0)].concat(), false);
    assert!(open_at(&[wedge(1.0), wedge(1.0)].concat(), TOL).is_some());
}

/// A cup with a skin of 0.0009 mm. Each of its edges has two facets, and its corners are
/// more than the tolerance apart. It has no edge in common with the two blocks that
/// touch, so it is in the part of the other bodies.
#[test]
fn a_skin_beside_two_blocks_that_touch_is_open() {
    let skin = 0.0009;
    let no_top = |low: f64, high: f64| -> Vec<Triangle> {
        block([low; 3], [high, high, 10.0]).into_iter().filter(|t| [t.a, t.b, t.c].iter().any(|p| p.z != 10.0)).collect()
    };
    let rim = |v: f64| [(v, v), (10.0 - v, v), (10.0 - v, 10.0 - v), (v, 10.0 - v)].map(|(x, y)| Point3::new(x, y, 10.0));
    let (out, inside) = (rim(0.0), rim(skin));
    let strips = (0..4).flat_map(|i| {
        let k = (i + 1) % 4;
        [Triangle::new(out[i], out[k], inside[k]), Triangle::new(out[i], inside[k], inside[i])]
    });
    let cup: Vec<Triangle> = no_top(0.0, 10.0).into_iter().chain(no_top(skin, 10.0 - skin)).chain(strips).collect();
    let blocks = [block([30.0, 0.0, 0.0], [40.0, 10.0, 10.0]), block([40.0, 0.0, 0.0], [50.0, 10.0, 10.0])].concat();
    assert_eq!(open_at(&blocks, TOL), None);
    assert!(open_at(&[blocks, cup].concat(), TOL).is_some());
}

/// Two tapers of 0.05 degrees on a block, all with the edge at X0 Z0. The top of the block
/// has a low facet there that is close to each wall of the tapers. The mesh is closed, and
/// the order of its facets does not change the answer (#9687).
#[test]
fn sharp_tapers_on_a_block_are_closed_in_each_order() {
    let at = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let rim = [at(0.0, 0.0), at(20.0, 0.0), at(20.0, 10.0), at(0.0, 10.0)];
    let top = (0..4).map(|i| Triangle::new(rim[i], rim[(i + 1) % 4], at(0.05, 5.0)));
    let mut facets: Vec<Triangle> = block([0.0, 0.0, -5.0], [20.0, 10.0, 0.0]);
    facets.retain(|t| [t.a, t.b, t.c].iter().any(|p| p.z != 0.0));
    facets.extend(top);
    for degrees in [0.05_f64, 0.045] {
        facets.extend(bar(&[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0 * degrees.to_radians().tan()]]));
    }
    for step in 1..facets.len() {
        assert_eq!(open_at(&facets, TOL), None, "order {step}");
        facets.rotate_left(step);
        facets.swap(0, step);
    }
}
