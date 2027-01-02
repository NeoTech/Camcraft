//! #9743: what looks like two edges and is not. A false hold stops a good job, so a round,
//! a stock that is known to a grid cell and a casting keep the answer of the other rules.
//! Provenance: our own fixtures; the milled rounds are those of the check of this rule.

use super::corner_contact::*;
use super::own_stock::{Job, hold, holds, own, stock};
use super::*;

use camcraft_app::commands::MoveFixture;
use camcraft_app::geometry::quat_from_axis_angle;

#[test]
fn a_round_stock_is_held_at_each_angle() {
    for deg in [0.0, 0.5, 37.0, 45.0] {
        let mut j = own(true);
        stock(&mut j, StockShape::Cylinder { diameter: 80.0, height: 50.0 }, 0.0);
        hold(&mut j, false);
        if deg != 0.0 {
            turn(&mut j, deg);
        }
        assert!(seat_check::findings(&j.0).is_empty(), "{deg}: {:?}", seat_check::findings(&j.0));
        top(&mut j, 49.0);
        posts(&j);
    }
    // One from a mesh with flats, at each place of a corner. A thin one too.
    for n in [12, 13, 14, 16, 20, 25, 120] {
        for k in 0..6 {
            for wide in [12.0, 60.0] {
                let j = from_mesh(&regular(n, wide, 360.0 / n as f64 * f64::from(k) / 12.0));
                assert!(holds(&j.0).is_empty(), "{n} flats, {k}, {wide}: {:?}", holds(&j.0));
            }
        }
    }
}

/// Where a vise stands that is turned by `deg` and closed on a round of `d`.
fn round_it(d: f64, deg: f64) -> Location {
    let ((s, c), r) = (deg.to_radians().sin_cos(), 0.5 * d);
    Location { rot: quat_from_axis_angle(2, deg.to_radians()), ..at(-r * s, r * c, 0.0) }
}

/// A round of `d` that Setup1 mills with a grid cell of 0.625 mm, in a vise of Setup2.
fn milled_round(d: f64) -> Job {
    milled(&regular(180, d, 0.0), StockShape::Box { dx: d + 8.0, dy: d + 8.0, dz: 29.0 }, d, 0.0)
}

/// A part of `outline` that Setup1 mills from `shape`, in a vise of Setup2 that is turned by
/// `deg` and closed on `d`.
fn milled(outline: &[(f64, f64)], shape: StockShape, d: f64, deg: f64) -> Job {
    let (world, mut h) = bare(Some(bar_of(outline, 27.0)), Some(AlignPreset::FlipX), shape);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    op(&world, &mut h, "Sides", part(), contour(27.0, 0.0));
    activate(&world, &mut h, "Setup2");
    h.execute(&world, InsertVise::new(&world, &low_vise(12.0).with_opening(d), Some("Setup2"), VisePlacement::At(round_it(d, deg))).expect("vise"));
    (world, h)
}

/// The frame that was cut free stands next to the square. It is not between the jaws.
#[test]
fn a_milled_square_is_judged_without_the_frame_round_it() {
    for (deg, held) in [(0.0, true), (90.0, true), (30.0, false), (3.0, false), (45.0, false)] {
        let (s, c) = f64::to_radians(deg).sin_cos();
        let all = holds(&milled(&regular(4, 35.0, 45.0), RAW, 35.0 * 0.5_f64.sqrt() * (s + c), deg).0);
        let edges = all.iter().any(|t| t.contains(EDGES));
        // On a grid, the older rule reads the edge short: it offers a seat, and that is refused.
        assert_eq!(!edges && all.is_empty(), held, "{deg}: {all:?}");
        assert_eq!(edges, !held, "{deg}: {all:?}");
    }
    // The corner of a hexagon bar lies between two lines of the grid.
    for (wide, deg, held) in [(20.0, 90.0, false), (20.0 * 0.75_f64.sqrt(), 0.0, true)] {
        let all = holds(&milled(&regular(6, 20.0, 0.0), RAW, wide, deg).0);
        assert_eq!(!all.iter().any(|t| t.contains(EDGES)), held, "hexagon at {deg}: {all:?}");
    }
}

/// The contact of a small round is shorter than a grid cell, and lies between two lines.
#[test]
fn a_milled_round_is_held_at_each_angle() {
    for d in [4.0, 6.0, 8.0] {
        let mut j = milled_round(d);
        for deg in [0.0, 5.0, 15.0, 35.0, 105.7] {
            j.1.execute(&j.0, MoveFixture::new(&j.0, "Vise 5 in", round_it(d, deg)).expect("move"));
            assert!(held_stock::held(&j.0, Some("Setup2")).is_ok_and(|h| h.is_some_and(|h| h.cell() > 0.6)));
            let all = holds(&j.0);
            assert!(all.iter().all(|t| !t.contains(EDGES)), "{d} at {deg}: {all:?}");
            if (d, deg) == (8.0, 105.7) {
                op(&j.0, &mut j.1, "Back", SrcRef::Stock, face(27.0));
                posts(&j);
                j.1.undo(&j.0);
                j.1.undo(&j.0);
            }
        }
    }
}

/// A round that is turned with its setup is known to a grid cell: it has the widest contact
/// that it can have, and the question to the user stays that of the cell.
#[test]
fn a_round_that_is_known_to_a_cell_is_not_two_edges() {
    for d in [6.0, 20.0] {
        let mut j = milled_round(d);
        j.1.execute(&j.0, AlignPartToSetup::turn_by(&j.0, "Setup2", [0.0, 0.0, 37.0], TurnPivot::PartCentre).expect("turn"));
        assert!(held_stock::rough(&j.0, Some("Setup2")).is_ok_and(|h| h.is_some_and(|h| !h.exact())));
        let all = holds(&j.0);
        assert!(all.len() == 1 && !all[0].contains(EDGES), "{d}: {all:?}");
    }
    // A square and its vise that are turned together.
    let mut j = milled(&regular(4, 35.0, 45.0), RAW, 35.0 * 0.5_f64.sqrt(), 0.0);
    j.1.execute(&j.0, AlignPartToSetup::turn_by(&j.0, "Setup2", [0.0, 0.0, 37.0], TurnPivot::PartCentre).expect("turn"));
    j.1.execute(&j.0, MoveFixture::new(&j.0, "Vise 5 in", round_it(35.0 * 0.5_f64.sqrt(), 37.0)).expect("move"));
    assert!(holds(&j.0).iter().all(|t| !t.contains(EDGES)), "{:?}", holds(&j.0));
}

/// A block of 100 x 60 x 50, turned by `deg`. Its two long sides have a point each 25 mm
/// that stands back by up to `noise`.
pub(super) fn casting(noise: f64, seed: u64, deg: f64) -> Mesh {
    let mut s = seed;
    let mut back = || {
        s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        noise * (s >> 40) as f64 / f64::from(1 << 24)
    };
    let (sin, cos) = deg.to_radians().sin_cos();
    let mut side = |way: f64| -> Vec<Point3> {
        let at = |k: usize| (25.0 * (k / 3) as f64 - 50.0, way * (30.0 - back()), 25.0 * (k % 3) as f64);
        (0..15).map(at).map(|(x, y, z)| Point3::new(x * cos - y * sin, x * sin + y * cos, z)).collect()
    };
    let (a, b) = (side(-1.0), side(1.0));
    let mut t = Vec::new();
    let mut quad = |p: Point3, q: Point3, r: Point3, u: Point3| t.extend([Triangle::new(p, q, r), Triangle::new(p, r, u)]);
    for k in (0..12).filter(|k| k % 3 < 2) {
        quad(a[k], a[k + 3], a[k + 4], a[k + 1]);
        quad(b[k + 3], b[k], b[k + 1], b[k + 4]);
    }
    for k in [0, 3, 6, 9] {
        quad(b[k], b[k + 3], a[k + 3], a[k]);
        quad(a[k + 2], a[k + 5], b[k + 5], b[k + 2]);
    }
    for k in [0, 1] {
        quad(b[k], a[k], a[k + 1], b[k + 1]);
        quad(a[k + 12], b[k + 12], b[k + 13], a[k + 13]);
    }
    Mesh::from_facets(t)
}

#[test]
fn the_high_points_of_a_casting_are_not_two_edges() {
    for seed in 0..10 {
        for noise in [0.05, 0.3] {
            let j = body_in_a_vise(casting(noise, seed, 0.0));
            let all = holds(&j.0);
            assert!(all.iter().all(|t| !t.contains(EDGES)), "{noise}, {seed}: {all:?}");
        }
        // Out of square by far more than it is uneven.
        let j = body_in_a_vise(casting(0.3, seed, 5.0));
        assert!(holds(&j.0).iter().any(|t| t.contains(EDGES)), "{seed}: {:?}", holds(&j.0));
    }
    // A slot in the side is not a casting.
    let slot = [(-50.0, -30.0), (-35.0, -30.0), (-35.0, -20.0), (35.0, -20.0), (35.0, -30.0), (50.0, -30.0), (50.0, 30.0), (-50.0, 30.0)];
    let p = |k: usize, z: f64| Point3::new(slot[k % 8].0, slot[k % 8].1, z);
    let sides = (0..8).flat_map(|k| [Triangle::new(p(k, 0.0), p(k + 1, 0.0), p(k + 1, 50.0)), Triangle::new(p(k, 0.0), p(k + 1, 50.0), p(k, 50.0))]);
    let ends = [[0, 1, 7], [1, 2, 7], [2, 3, 7], [3, 6, 7], [3, 4, 6], [4, 5, 6]];
    let ends = ends.iter().flat_map(|[a, b, c]| [Triangle::new(p(*a, 0.0), p(*c, 0.0), p(*b, 0.0)), Triangle::new(p(*a, 50.0), p(*b, 50.0), p(*c, 50.0))]);
    let mut j = body_in_a_vise(Mesh::from_facets(sides.chain(ends).collect()));
    assert!(holds(&j.0).is_empty(), "{:?}", holds(&j.0));
    turn(&mut j, 5.0);
    refused(&j);
}
