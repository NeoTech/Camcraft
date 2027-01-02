//! #9377: the outer bound of a cut that the columns cannot follow.
//! Provenance: our own geometry, computed by hand.

use super::*;
use crate::cl::{ArcMove, ArcPlane};
use crate::geo2d::Point2;

fn feed(from: [f64; 3], to: [f64; 3], axis: Option<[f64; 3]>) -> Move {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Move { axis, ..Move::new(MoveKind::Feed, p(from), p(to), Some(100.0)) }
}

fn near(got: Option<(Point3, Point3)>, want: ([f64; 3], [f64; 3])) {
    let (lo, hi) = got.expect("a box");
    for (got, want) in [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z].into_iter().zip(want.0.into_iter().chain(want.1)) {
        assert!((got - want).abs() < 1e-9, "{lo:?} {hi:?}");
    }
}

/// A tool of radius 5 and 40 long, with 1 mm round it.
#[test]
fn the_box_goes_from_the_tip_along_the_axis() {
    let upright = [feed([0.0; 3], [10.0, 0.0, 0.0], None)];
    near(reach(&upright, 5.0, 40.0), ([-6.0, -6.0, -1.0], [16.0, 6.0, 41.0]));
    let from_the_front = [feed([0.0; 3], [10.0, 0.0, 0.0], Some([0.0, -1.0, 0.0]))];
    near(reach(&from_the_front, 5.0, 40.0), ([-6.0, -41.0, -6.0], [16.0, 1.0, 6.0]));
    let two = [feed([0.0; 3], [10.0, 0.0, 0.0], None), feed([10.0, 0.0, 0.0], [10.0, 0.0, 0.0], Some([0.6, 0.0, 0.8]))];
    near(reach(&two, 5.0, 40.0), ([-46.0; 3], [56.0, 46.0, 46.0]));
}

#[test]
fn an_arc_is_in_the_box_and_a_turned_part_has_none() {
    let mut arc = feed([10.0, 0.0, 0.0], [0.0, 10.0, 0.0], None);
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: false, plane: ArcPlane::Xy });
    let (lo, hi) = reach(&[arc], 0.0, 1.0).expect("a box");
    assert!(lo.x <= -10.0 && lo.y <= -10.0 && hi.x >= 10.0 && hi.y >= 10.0, "{lo:?} {hi:?}");
    let mut turned = feed([0.0; 3], [1.0, 0.0, 0.0], None);
    turned.rotary = Some(90.0);
    assert_eq!(reach(&[turned], 5.0, 40.0), None);
    assert_eq!(reach(&[feed([f64::NAN, 0.0, 0.0], [0.0; 3], None)], 5.0, 40.0), None);
    assert_eq!(reach(&[], 5.0, 40.0), None);
}

/// Each point of the box is under a strip.
#[test]
fn the_strips_go_over_the_whole_box() {
    for (x, y) in [(100.0, 7.0), (7.0, 100.0), (90.0, 61.0), (2000.0, 1500.0)] {
        let (moves, r) = strips(Point3::new(3.0, -5.0, 2.0), Point3::new(3.0 + x, -5.0 + y, 9.0));
        assert!(moves.iter().all(|m| m.from.z == 2.0 && m.to.z == 2.0), "{x} x {y}");
        for i in 0..=40 {
            for j in 0..=40 {
                let p = (3.0 + x * f64::from(i) / 40.0, -5.0 + y * f64::from(j) / 40.0);
                let under = |m: &Move| {
                    let (dx, dy) = (p.0.clamp(m.from.x.min(m.to.x), m.from.x.max(m.to.x)) - p.0, p.1.clamp(m.from.y.min(m.to.y), m.from.y.max(m.to.y)) - p.1);
                    dx.hypot(dy) <= r + 1e-9
                };
                assert!(moves.iter().any(under), "{x} x {y}: {p:?}");
            }
        }
    }
}

/// Two holes 84 apart, down to Z-3, with the traverse between them at `low`. The tool has a radius of 5 and is 40 long.
fn two_holes(low: f64, axis: Option<[f64; 3]>) -> Vec<Move> {
    let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let go = |kind, from, to| Move { axis, ..Move::new(kind, from, to, None) };
    let hole = |x: f64| [go(MoveKind::Rapid, p(x, low), p(x, 35.0)), go(MoveKind::Feed, p(x, 35.0), p(x, -3.0)), go(MoveKind::Rapid, p(x, -3.0), p(x, low))];
    let mut all = hole(-42.0).to_vec();
    all.push(go(MoveKind::Rapid, p(-42.0, low), p(42.0, low)));
    all.extend(hole(42.0));
    all
}

fn is_in(inner: (Point3, Point3), outer: &(Point3, Point3)) -> bool {
    let ((a, b), (lo, hi)) = (inner, outer);
    a.x >= lo.x && a.y >= lo.y && a.z >= lo.z && b.x <= hi.x && b.y <= hi.y && b.z <= hi.z
}

/// #10160: what stands between two holes is in no box, and each move is whole in one. A low traverse takes all over its own tip only.
#[test]
fn each_run_of_an_upright_tool_has_its_box() {
    const TOOL: (f64, f64) = (5.0, 40.0);
    for axis in [None, Some([0.0, 0.0, 1.0])] {
        for low in [55.0, 12.0] {
            let moves = two_holes(low, axis);
            let all = boxes(&moves, TOOL, 100).expect("boxes");
            assert_eq!(all.len(), 3, "a hole, the traverse, a hole");
            for m in &moves {
                let own = reach(std::slice::from_ref(m), TOOL.0, TOOL.1).expect("a box");
                assert!(all.iter().any(|b| is_in(own, b)), "Z{low}: {m:?}");
            }
            let over_the_middle = all.iter().filter(|(lo, hi)| lo.x < 0.0 && hi.x > 0.0).map(|(lo, _)| lo.z).fold(f64::INFINITY, f64::min);
            assert_eq!(over_the_middle, low - MARGIN, "the least height that is cut between the holes");
        }
    }
}

/// A feed from one hole to the next can cut on its way, so it joins the two. A sloped rapid is a traverse.
#[test]
fn only_a_rapid_parts_two_runs() {
    let mut moves = two_holes(12.0, None);
    moves[3].kind = MoveKind::Feed;
    assert_eq!(boxes(&moves, (5.0, 40.0), 100).map(|b| b.len()), Some(1));
    let mut moves = two_holes(12.0, None);
    (moves[3].to.z, moves[4].from.z) = (30.0, 30.0);
    assert_eq!(boxes(&moves, (5.0, 40.0), 100).map(|b| b.len()), Some(3));
}

/// With a tool that leans, also on one move, with a gap in the path, or with too many boxes, the one box round all moves stays.
#[test]
fn a_leaning_tool_and_too_many_runs_have_the_one_box() {
    let one = |moves: &[Move], most: usize| {
        let (all, want) = (boxes(moves, (5.0, 40.0), most).expect("boxes"), reach(moves, 5.0, 40.0).expect("a box"));
        all.len() == 1 && is_in(want, &all[0]) && is_in(all[0], &want)
    };
    let upright = two_holes(55.0, None);
    assert!(!one(&upright, 3) && one(&upright, 2) && one(&upright, 0));
    for (i, kind) in [(3, MoveKind::Rapid), (5, MoveKind::Feed)] {
        let mut leans = upright.clone();
        assert_eq!(leans[i].kind, kind);
        leans[i].axis = Some([0.6, 0.0, 0.8]);
        assert!(one(&leans, 100), "one move leans: {kind:?}");
    }
    // The traverse starts 1 mm beside the end of the move before it.
    let mut gap = upright.clone();
    gap[3].from.y = 1.0;
    assert!(one(&gap, 100), "a gap");
    assert!(one(&two_holes(55.0, Some([0.0, 0.0, -1.0])), 100), "from below");
}
