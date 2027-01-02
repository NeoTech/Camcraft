//! #9505 rows 1A and 1B: a lying round model says no small grip on a top. The proof is
//! a regular prism that lies level; a model that it misses keeps its word.
//! Provenance: our own fixtures; the numbers are those of the rows of the issue.

use super::super::own_stock::own;
use super::grip_material::{mesh_from, placed_block, polar_prism};
use super::grip_sources::{round_ring, turned};
use super::*;

/// `ring` as a bar of `long` that lies along X, turned by `deg` about Z, from X `x0`,
/// with its lowest edge at the height `up`.
fn bar(ring: &[(f64, f64)], long: f64, deg: f64, (x0, up): (f64, f64)) -> Vec<Triangle> {
    let upright = polar_prism(ring, 0.0, long);
    let low = upright.facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| q.y).fold(f64::INFINITY, f64::min);
    let lay = |q: Point3| Point3::new(q.z, q.x, q.y - low);
    let lying = Mesh::from_facets(upright.facets.iter().map(|t| Triangle::new(lay(t.a), lay(t.b), lay(t.c))).collect::<Vec<_>>());
    let to = |q: Point3| Point3::new(q.x + x0, q.y, q.z + up);
    turned(&lying, deg, 0.0).facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect()
}

/// The words on a small grip of `facets` as the stock, on a plate of 12 x 12 in.
fn on_a_plate(facets: Vec<Triangle>) -> Vec<String> {
    let mut j = own(false);
    mesh_from(&mut j, "billet", Mesh::from_facets(facets));
    let params = plate::preset("12 x 12 in").expect("preset").params();
    j.1.execute(&j.0, InsertPlate::new(&j.0, &params, None, PlatePlacement::At(at(-152.4, -152.4, 0.0))).expect("plate"));
    seat_check::findings(&j.0).into_iter().map(|f| f.what).filter(|w| w.contains("to hold the part")).collect()
}

#[test]
fn a_lying_round_model_is_no_small_grip() {
    // (diameter, facets, turn of a facet, length, turn about Z, height over the plate).
    let rows = [
        (2.0, 12, 0.5, 15.0, 1.0, 0.0),
        (2.5, 12, 0.5, 15.0, 1.0, 0.0),
        (3.0, 12, 0.5, 5.0, 1.0, 0.0),
        (2.2, 16, 0.5, 5.0, 5.0, 0.0),
        (25.0, 24, 0.502, 15.0, 0.0, 0.0195),
        (50.0, 48, 0.505, 15.0, 0.0, 0.0195),
    ];
    let mut wrong = Vec::new();
    for (d, n, turn, long, deg, up) in rows {
        let said = on_a_plate(bar(&round_ring(d, n, turn), long, deg, (1.0, up)));
        if !said.is_empty() {
            wrong.push(format!("{d} mm of {n} facets: {said:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_bar_that_is_no_regular_prism_keeps_its_word() {
    // Each is the first row above with one change away from the plate.
    let ring = round_ring(2.0, 12, 0.5);
    let row = |ring: &[(f64, f64)]| bar(ring, 15.0, 1.0, (1.0, 0.0));
    let mut off = ring.clone();
    off[2].1 -= 0.01;
    let mut sector = ring.clone();
    sector.remove(2);
    let mut lug = row(&ring);
    lug.extend(cube(Point3::new(6.0, -0.05, 1.8), Point3::new(6.3, 0.25, 2.2)).facets.iter().copied());
    for (case, facets) in [("a corner off the circle", row(&off)), ("a sector missing", row(&sector)), ("a lug", lug)] {
        assert!(!on_a_plate(facets).is_empty(), "{case}");
    }
}

#[test]
fn a_round_model_that_reaches_half_a_millimetre_onto_a_block_says_it() {
    // The line of its side is a length too, and 0.5 mm of it is on the block.
    let mut j = own(false);
    mesh_from(&mut j, "billet", Mesh::from_facets(bar(&round_ring(2.0, 12, 0.5), 15.0, 0.0, (9.5, 0.0))));
    let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
    let all = seat_check::findings(&j.0);
    assert!(all.iter().any(|f| f.fixture == name && f.what.contains("only 0.500 mm")), "{all:?}");
}

#[test]
fn a_round_model_whose_flat_is_over_the_edge_of_a_block_in_part_says_it() {
    // (diameter, facets, the length that is said). 0.1 mm of the flat bottom is on the
    // block and the axis is off it. The contact is read up to 0.02 mm over the top, so
    // 0.02 / tan(360 / facets) of the next facet adds to the flat.
    let rows = [(20.0, 12, 0.135), (50.0, 12, 0.135), (25.0, 24, 0.175), (50.0, 48, 0.252)];
    let mut wrong = Vec::new();
    for (d, n, word) in rows {
        let half = 0.5 * d * (180.0 / f64::from(n)).to_radians().sin();
        // At the edge at +Y and at that at -Y, with the facets in both orders.
        for (side, back) in [(1.0, false), (1.0, true), (-1.0, false), (-1.0, true)] {
            let mut facets = bar(&round_ring(d, n, 0.5), 30.0, 0.0, (-15.0, 0.0));
            let shift = |q: Point3| Point3::new(q.x, q.y + side * (10.0 - 0.1 + half), q.z);
            facets = facets.iter().map(|t| Triangle::new(shift(t.a), shift(t.b), shift(t.c))).collect();
            if back {
                facets.reverse();
            }
            let mut j = own(false);
            mesh_from(&mut j, "billet", Mesh::from_facets(facets));
            let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
            let all = seat_check::findings(&j.0);
            let word = format!("only {word:.3} mm");
            if !all.iter().any(|f| f.fixture == name && f.what.contains(&word)) {
                wrong.push(format!("{d} mm of {n} facets at {side}, reversed {back}: {all:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_big_bar_that_is_rolled_a_little_and_hangs_off_a_block_says_it() {
    // 80 mm with 12 sides, rolled by 0.03 degrees: the upper edge of the flat is 0.011 mm
    // up, over the block no more, and the axis is 20 mm off it.
    let mut wrong = Vec::new();
    for (side, turn) in [(1.0, 0.501_015), (-1.0, 0.498_985)] {
        let facets = bar(&round_ring(80.0, 12, turn), 30.0, 0.0, (-15.0, 0.0));
        let shift = |q: Point3| Point3::new(q.x, q.y + side * 20.2322, q.z);
        let mut j = own(false);
        let moved = facets.iter().map(|t| Triangle::new(shift(t.a), shift(t.b), shift(t.c))).collect::<Vec<_>>();
        mesh_from(&mut j, "billet", Mesh::from_facets(moved));
        let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
        let all = seat_check::findings(&j.0);
        if !all.iter().any(|f| f.fixture == name && f.what.contains("only 0.135 mm")) {
            wrong.push(format!("at {side}: {all:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
