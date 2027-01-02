//! Gate map: covers app::operation::probe_plain. Provenance: our own numbers.

use super::*;
use crate::probing::{ProbeDir, ProbeMode, ProbeParams, probe_cycle};

fn made(mode: ProbeMode, dir: ProbeDir, size: [f64; 2]) -> Toolpath {
    let target = Point3::new(7.0, -4.0, 20.0);
    let p = ProbeParams { mode, dir, dir_y: ProbeDir::YPos, target, radius: 12.0, size, ball_diameter: 4.0, approach: 5.0, overtravel: 1.0, backoff: 1.0, fast_feed: 300.0, slow_feed: 30.0, depth: 3.0, inset: 5.0, clearance_z: 45.0 };
    probe_cycle(&p).expect("a cycle")
}

/// The places at which the path goes down from its clearance.
fn places(path: &Toolpath) -> usize {
    path.moves.iter().filter(|m| m.from.z == 45.0 && m.to.z < 45.0).count()
}

/// Each mode and direction, with the number of places where it goes down. Only the face
/// from above is one plain touch: an edge or a bore goes down at one place too, and then
/// touches a side.
#[test]
fn only_the_face_from_above_is_one_plain_touch() {
    use {ProbeDir as D, ProbeMode as M};
    let square = [30.0, 40.0];
    let all = [
        (M::Face, D::ZNeg, square, 1), (M::Face, D::XPos, square, 1), (M::Face, D::XNeg, square, 1), (M::Face, D::YPos, square, 1), (M::Face, D::YNeg, square, 1),
        (M::Edge, D::XPos, square, 1), (M::Edge, D::XNeg, square, 1), (M::Edge, D::YPos, square, 1), (M::Edge, D::YNeg, square, 1),
        (M::Corner, D::XPos, square, 2), (M::Corner, D::XNeg, square, 2),
        (M::Bore, D::ZNeg, square, 1), (M::Boss, D::ZNeg, square, 4),
        (M::RectBoss, D::ZNeg, square, 4), (M::RectBoss, D::ZNeg, [30.0, 0.0], 2), (M::RectBoss, D::ZNeg, [0.0, 40.0], 2),
        (M::RectPocket, D::ZNeg, square, 1), (M::RectPocket, D::ZNeg, [30.0, 0.0], 1), (M::RectPocket, D::ZNeg, [0.0, 40.0], 1),
    ];
    for (mode, dir, size, down) in all {
        let path = made(mode, dir, size);
        assert_eq!(places(&path), down, "{mode:?} {dir:?} {size:?}");
        assert_eq!(is_plain(&path), (mode, dir) == (M::Face, D::ZNeg), "{mode:?} {dir:?} {size:?}");
    }
}

/// The place that is read is the one where the path goes down, not the zero.
#[test]
fn the_way_is_at_the_touch() {
    let found = way(&made(ProbeMode::Face, ProbeDir::ZNeg, [0.0; 2])).expect("plain");
    assert_eq!((found.touch, found.low, found.start), (Point3::new(7.0, -4.0, 20.0), 19.0, 45.0));
}

/// One move beside the place, a touch that searches to a side, or no touch is not plain.
#[test]
fn a_path_with_one_other_place_is_not_plain() {
    let path = made(ProbeMode::Face, ProbeDir::ZNeg, [0.0; 2]);
    for at in 0..path.moves.len() {
        for shift in [(1.0, 0.0), (0.0, 1.0)] {
            let mut other = path.clone();
            let to = other.moves[at].to;
            other.moves[at].to = Point3::new(to.x + shift.0, to.y + shift.1, to.z);
            assert!(!is_plain(&other), "move {at}");
        }
    }
    let mut side = path.clone();
    side.probes[1].target.x += 1.0;
    assert!(!is_plain(&side));
    let mut level = path.clone();
    level.probes[0].target.z = level.moves[level.probes[0].index].to.z;
    assert!(!is_plain(&level));
    let mut none = path;
    none.probes.clear();
    assert!(!is_plain(&none));
}
