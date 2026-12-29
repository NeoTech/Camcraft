//! Unit tests of the end of a cutter and of the move that backs it out (#9649).
//! Provenance: our own cases; the sphere, the corner circle and the cone are handbook geometry.

use camcraft_sim::cl::{ArcMove, ArcPlane, Move, MoveKind};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;

use super::{backs_out, Cutter};

const FLAT: Cutter = Cutter { r: 5.0, ball: false, corner: None, point: None };

fn rises(c: Cutter, want: &[(f64, f64)]) {
    for &(radius, h) in want {
        assert!((c.rise(radius) - h).abs() < 1e-12, "at {radius}: {} is not {h}", c.rise(radius));
    }
}

#[test]
fn the_end_of_each_cutter_rises_from_its_tip_to_its_rim() {
    rises(FLAT, &[(0.0, 0.0), (3.0, 0.0), (5.0, 0.0)]);
    // A sphere of radius 5: the 3-4-5 triangle.
    rises(Cutter { ball: true, ..FLAT }, &[(0.0, 0.0), (3.0, 1.0), (4.0, 2.0), (5.0, 5.0), (6.0, 5.0)]);
    // A corner of radius 2: flat to radius 3, then a circle about (3, 2).
    rises(Cutter { corner: Some(2.0), ..FLAT }, &[(0.0, 0.0), (3.0, 0.0), (4.2, 0.4), (5.0, 2.0)]);
    rises(Cutter { point: Some(0.5), ..FLAT }, &[(0.0, 0.0), (3.0, 1.5), (5.0, 2.5)]);
}

fn mv(to: [f64; 3], axis: Option<[f64; 3]>) -> Move {
    let from = Point3::new(1.0, 2.0, 3.0);
    let end = Point3::new(from.x + to[0], from.y + to[1], from.z + to[2]);
    Move { axis, ..Move::new(MoveKind::Rapid, from, end, None) }
}

#[test]
fn an_upright_cutter_backs_out_straight_up_or_stands() {
    for up in [[0.0, 0.0, 4.0], [0.0, 0.0, 0.0], [1e-12, -1e-12, 4.0]] {
        assert!(backs_out(&mv(up, None)), "{up:?}");
    }
    for other in [[0.0, 0.0, -4.0], [1e-6, 0.0, 4.0], [0.0, 1e-6, 4.0], [3.0, 0.0, 4.0], [3.0, 0.0, 0.0]] {
        assert!(!backs_out(&mv(other, None)), "{other:?}");
    }
    // A full circle and a helix that ends over its start are no way out.
    for to in [[0.0, 0.0, 0.0], [0.0, 0.0, 4.0]] {
        let arc = Some(ArcMove { center: Point2::new(3.0, 2.0), ccw: true, plane: ArcPlane::Xy });
        assert!(!backs_out(&Move { arc, ..mv(to, None) }), "{to:?}");
    }
}

#[test]
fn a_turned_cutter_backs_out_along_its_own_axis_only() {
    // The axis of A90, and the same direction with a length of 2.
    for w in [[0.0, -1.0, 0.0], [0.0, -2.0, 0.0]] {
        assert!(backs_out(&mv([0.0, -4.0, 0.0], Some(w))), "{w:?}");
        for other in [[0.0, 4.0, 0.0], [0.0, 0.0, 4.0], [3.0, -4.0, 0.0]] {
            assert!(!backs_out(&mv(other, Some(w))), "{w:?} {other:?}");
        }
    }
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    assert!(backs_out(&mv([0.0, -4.0 * s, 4.0 * c], Some([0.0, -s, c]))));
    assert!(!backs_out(&mv([0.0, 4.0 * s, -4.0 * c], Some([0.0, -s, c]))));
}
