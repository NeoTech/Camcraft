//! #9505: a thin contact is read as the one piece through a place, never as the sum of
//! pieces across air.
//! Provenance: our own fixtures; the angle is the smallest example of the scan of the
//! issue.

use super::super::own_stock::own;
use super::grip_material::{mesh_from, mesh_stock, placed_block};
use super::*;

use camcraft_app::geometry::quat_from_axis_angle;

/// One small grip on `name` with `words`, and no hold.
fn says(j: &(World, History), name: &str, words: &str, case: &str) {
    let all = seat_check::findings(&j.0);
    let small: Vec<_> = all.iter().filter(|f| f.fixture == name && f.level == Level::Unchecked && f.what.contains("too small")).collect();
    assert!(small.len() == 1 && small[0].what.contains(words) && of(&j.0, Level::Hold).is_empty(), "{case}: {all:?}");
}

/// An angle of 50 x 40 mm, 20 mm high, with walls of 0.5 mm, as one closed body. Its
/// outer corner is at the origin.
fn angle() -> Mesh {
    let ring = [(0.0, 0.0), (50.0, 0.0), (50.0, 0.5), (0.5, 0.5), (0.5, 40.0), (0.0, 40.0)];
    let corner = |k: usize, z: f64| Point3::new(ring[k].0, ring[k].1, z);
    let mut t: Vec<Triangle> = Vec::new();
    for [a, b, c] in [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]] {
        t.push(Triangle::new(corner(a, 0.0), corner(c, 0.0), corner(b, 0.0)));
        t.push(Triangle::new(corner(a, 20.0), corner(b, 20.0), corner(c, 20.0)));
    }
    for k in 0..ring.len() {
        let n = (k + 1) % ring.len();
        t.push(Triangle::new(corner(k, 0.0), corner(n, 0.0), corner(n, 20.0)));
        t.push(Triangle::new(corner(k, 0.0), corner(n, 20.0), corner(k, 20.0)));
    }
    Mesh::from_facets(t)
}

#[test]
fn the_corner_of_a_thin_angle_on_a_turned_block_says_its_wall() {
    // A regression pin: it does not pin the one-piece reading. Each of these places says
    // its word without it too; the scan of the issue saw some of these distances silent
    // in its own set-up. `two_walls_with_air_between_them_are_not_one_wall` pins it.
    // The corner is `over` mm past the middle of the side of a block turned 40 degrees.
    // The block is a square: turned 220 degrees it is the same steel, read from the
    // other end.
    let (sin, cos) = 40.0_f64.to_radians().sin_cos();
    for turn in [40.0_f64, 220.0] {
        for over in [1.4, 1.5, 1.6, 1.8, 2.0, 2.2] {
            let mut j = own(false);
            mesh_from(&mut j, "billet", angle());
            let back = 10.0 - over;
            let to = Location { pos: Point3::new(-back * cos, -back * sin, -20.0), rot: quat_from_axis_angle(2, turn.to_radians()) };
            let name = placed_block(&mut j, to);
            says(&j, &name, "only 0.50", &format!("{over} over, turned {turn}"));
        }
    }
}

#[test]
fn two_walls_with_air_between_them_are_not_one_wall() {
    // Two walls of 0.7 mm, 0.2 mm apart, joined 5 mm up: every line across one of them
    // crosses the air into the other within 1.2 mm.
    let p = Point3::new;
    let mut j = own(false);
    mesh_stock(&mut j, "billet", &[
        (p(-0.8, -4.0, 0.0), p(-0.1, 4.0, 6.0)),
        (p(0.1, -4.0, 0.0), p(0.8, 4.0, 6.0)),
        (p(-0.8, -4.0, 5.0), p(0.8, 4.0, 6.0)),
    ]);
    let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
    says(&j, &name, "only 0.700 mm", "two walls");
    // With no air between them they are one body of 1.6 mm.
    let mut j = own(false);
    mesh_stock(&mut j, "billet", &[(p(-0.8, -4.0, 0.0), p(0.8, 4.0, 6.0))]);
    placed_block(&mut j, at(0.0, 0.0, -20.0));
    assert!(seat_check::findings(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));
}

#[test]
fn thin_ribs_with_air_between_them_on_a_turned_block_say_one_rib() {
    // Review 2 of #10527: the line across one rib reached into the next within 1.2 mm.
    let p = Point3::new;
    let to = Location { pos: Point3::new(0.0, 0.0, -20.0), rot: quat_from_axis_angle(2, 10.0_f64.to_radians()) };
    for (ribs, wide, air, words) in [(2_u32, 0.9, 0.3, "only 0.900 mm"), (4, 0.5, 0.5, "only 0.500 mm")] {
        let all = f64::from(ribs) * (wide + air) - air;
        let mut boxes: Vec<(Point3, Point3)> = (0..ribs)
            .map(|k| {
                let x = -0.5 * all + f64::from(k) * (wide + air);
                (p(x, -4.0, 0.0), p(x + wide, 4.0, 6.0))
            })
            .collect();
        boxes.push((p(-0.5 * all, -4.0, 5.0), p(0.5 * all, 4.0, 6.0)));
        let mut j = own(false);
        mesh_stock(&mut j, "billet", &boxes);
        let name = placed_block(&mut j, to);
        says(&j, &name, words, &format!("{ribs} ribs"));
    }
}
