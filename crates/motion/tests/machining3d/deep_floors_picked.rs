//! #10284: the level of a deep flat floor and the picked start and exit
//! points of a 3D Pocket (#3329). A floor whose level cannot keep a point
//! is left and named; the operation is not refused for it.
//! Provenance: our own fixtures (blocks and pads). No vendor mesh.
//!
//! Gate map (#10284): covers camcraft_motion::machining3d (deep_floors,
//! ladder, level_seam).

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::machining2d::{PassStart, PocketStrategy};
use camcraft_motion::machining3d::{Entry3D, FLOORS_LEFT, LevelSeam, pocket3d_picked};

use super::blind_floor::params;
use super::deep_floors::{R, any, by_the_pad, floor_and_pad, lap, pad, rect};

/// A start point beside the wide pad is out of the reach of the other
/// pad's level. That level is left and named, as an entry is.
#[test]
fn a_start_point_that_a_floor_cannot_keep_leaves_that_floor() {
    let mut f = floor_and_pad([-8.0; 4]);
    f.extend(pad([60.0, 10.0, 80.0, 30.0], -14.0, [-7.0; 4]));
    let mut p = params(Entry3D::Plunge, PocketStrategy::OffsetRings, 5.0, -14.0);
    p.pass_start = PassStart::Outside;
    let seam = LevelSeam { start: Some(Point2::new(20.0, 3.0)), ..LevelSeam::default() };
    let t = pocket3d_picked(&f, &rect(90.0, 40.0), None, &p, false, None, None, &seam).expect("the pick refuses no floor's operation");
    assert!(lap(&t, -8.0, by_the_pad) > 0.0);
    assert_eq!(lap(&t, -7.0, any), 0.0);
    assert!(t.notes.iter().any(|n| n.starts_with(FLOORS_LEFT) && n.contains("Z-7 (")), "{:?}", t.notes);
}

/// The wide floor has a tail 0.4 mm wide that ends beside the start point.
/// The pass starts at the tail's end, but a helix has room on the wide
/// part only, too far from the point: the floor is left and named.
#[test]
fn a_start_point_far_from_the_only_room_to_go_down_leaves_that_floor() {
    let mut f = pad([0.0, 0.0, 90.0, 40.0], -20.0, [-14.0; 4]);
    f.extend(pad([45.0, 10.0, 65.0, 30.0], -14.0, [-8.0; 4]));
    f.extend(pad([20.0, 10.0, 45.0, 10.4], -14.0, [-8.0; 4]));
    let mut p = params(Entry3D::Helix, PocketStrategy::OffsetRings, 5.0, -14.0);
    p.pass_start = PassStart::Outside;
    let run = |start: Option<Point2>| {
        let seam = LevelSeam { start, ..LevelSeam::default() };
        pocket3d_picked(&f, &rect(90.0, 40.0), None, &p, false, None, None, &seam).expect("plan")
    };
    assert!(lap(&run(None), -8.0, any) > 0.0);
    let t = run(Some(Point2::new(20.0, 3.0)));
    assert_eq!(lap(&t, -8.0, any), 0.0);
    assert!(lap(&t, -5.0, any) > 0.0 && lap(&t, -10.0, any) > 0.0, "the planes keep their cuts");
    assert!(t.notes.iter().any(|n| n.starts_with(FLOORS_LEFT) && n.contains("Z-8 (")), "{:?}", t.notes);
}

/// The exit point is a law of the last level. Under the floor at Z-8 is
/// only metal, so its level is the last one, and it ends far from the
/// point that the plane Z-5 keeps: the floor is left, not the operation.
#[test]
fn an_exit_point_that_a_floor_cannot_keep_leaves_that_floor() {
    let mut f = pad([0.0, 0.0, 90.0, 40.0], -20.0, [-8.0; 4]);
    f.extend(pad([30.0, 0.0, 90.0, 40.0], -8.0, [-5.0; 4]));
    let p = params(Entry3D::Plunge, PocketStrategy::Zigzag, 5.0, -14.0);
    let seam = |exit: Option<Point2>| LevelSeam { exit, ..LevelSeam::default() };
    let run = |exit: Option<Point2>| pocket3d_picked(&f, &rect(90.0, 40.0), None, &p, false, None, None, &seam(exit));
    let free = run(None).expect("plan");
    assert!(lap(&free, -8.0, any) > 0.0);
    let end = free.moves.iter().rfind(|m| m.kind == MoveKind::Feed && (m.to.z + 5.0).abs() < 1e-9).expect("Z-5").to;
    assert!(end.x > 30.0 + 2.0 * R, "the plane ends far from the floor: {end:?}");
    let t = run(Some(Point2::new(end.x, end.y))).expect("the exit point is kept by the plane");
    assert_eq!(lap(&t, -8.0, any), 0.0);
    assert!(t.notes.iter().any(|n| n.starts_with(FLOORS_LEFT)), "{:?}", t.notes);
}
