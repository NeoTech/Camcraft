//! Pins of #9398 on the cuts that come into the record. The jobs are in
//! `tests/drill_prior/carried_rib_9373.rs`. Provenance: our own synthetic fixtures.

use super::*;
use crate::cl::{ArcPlane, MoveKind};

/// The row-major turn by `deg` about X, then by `z` about Z.
fn turn(deg: f64, z: f64) -> CarryTurn {
    let ((s, c), (sz, cz)) = (deg.to_radians().sin_cos(), z.to_radians().sin_cos());
    CarryTurn::from_matrix([[cz, -sz * c, sz * s], [sz, cz * c, -cz * s], [0.0, s, c]], [3.0, -2.0, 7.0]).expect("turn")
}

fn feed(from: [f64; 3], to: [f64; 3]) -> Move {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Move::new(MoveKind::Feed, p(from), p(to), Some(600.0))
}

fn cut(moves: Vec<Move>) -> Ahead {
    Ahead {
        name: "Cut".into(),
        kind: crate::operation::OpType::Slot,
        path: 1,
        radius: 6.0,
        lift: 0.0,
        ball: false,
        cone: None,
        drill: false,
        flat_bottom: true,
        corner: None,
        tip: None,
        nose: None,
        band: 0.0,
        leave: 0.0,
        cut: true,
        step: true,
        suppressed: false,
        moves,
        setup: None,
    }
}

/// A chain with one operation in each setup; `turns` lead into the second one and the ones after it.
fn chain(turns: &[CarryTurn], moves: &[Move]) -> Chain {
    let turns = std::iter::once(None).chain(turns.iter().copied().map(Some));
    Chain { segments: turns.map(|turn| Segment { setup: None, turn, ops: vec![cut(moves.to_vec())] }).collect() }
}

/// The operations in the record, with that of the first setup.
fn count(turns: &[CarryTurn], moves: &[Move]) -> usize {
    in_record(&chain(turns, moves))
}

fn in_record(c: &Chain) -> usize {
    let n = first_tilt(c).expect("an angled turn");
    up_to(c, n, true).segments.iter().map(|s| s.ops.len()).sum()
}

fn near(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
}

/// The points of an arc turned back and turned again are its points.
#[test]
fn an_arc_is_turned_back_with_its_middle() {
    let t = [turn(0.0, 30.0), turn(0.0, -47.0)];
    let arc = feed([5.0, 0.0, 4.0], [0.0, 5.0, 3.0]).with_arc(Point2::new(0.0, 0.0), true);
    let was = turned_back(&arc, &t).expect("an arc");
    let again = |p: Point3| t.iter().fold(p, |p, t| t.apply(p));
    let c = was.arc.expect("still an arc");
    assert!(near(again(was.from), arc.from) && near(again(was.to), arc.to), "{was:?}");
    let middle = again(Point3::new(c.center.x, c.center.y, 0.0));
    assert!(middle.x.abs() < 1e-9 && middle.y.abs() < 1e-9 && c.ccw, "{middle:?}");
}

/// An arc out of XY is left out. Half a circle in XZ keeps its sweep in half a turn about Z,
/// and it would go under its middle and not over it.
#[test]
fn an_arc_out_of_xy_is_left_out() {
    let half = CarryTurn::from_matrix([[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]], [0.0; 3]).expect("turn");
    let arc = |plane| feed([5.0, 0.0, 0.0], [-5.0, 0.0, 0.0]).with_arc_in(Point2::new(0.0, 0.0), true, plane);
    assert!(turned_back(&arc(ArcPlane::Xy), &[half]).is_some());
    assert!(turned_back(&arc(ArcPlane::Xz), &[half]).is_none());
}

/// The noise of the turn can put the ends of a very short arc in the other order: that is a
/// full circle then, and it is left out.
#[test]
fn a_short_arc_does_not_become_a_circle() {
    let t = [turn(0.0, 30.0)];
    let sweep = |m: &Move| m.arc.expect("arc").radius_sweep(m.from, m.to).1;
    let mut left_out = 0;
    for i in 0..2000 {
        let a = f64::from(i) * 0.003;
        let (x, y) = (40.0 + 5.0 * a.cos(), 30.0 + 5.0 * a.sin());
        let next = if a.cos() > 0.0 { y.next_up() } else { y.next_down() };
        let m = feed([x, y, 4.0], [x, next, 4.0]).with_arc(Point2::new(40.0, 30.0), true);
        match turned_back(&m, &t) {
            Some(b) => assert!((sweep(&b) - sweep(&m)).abs() < 1e-6, "{a}"),
            None => left_out += 1,
        }
    }
    assert!(left_out > 0, "no arc of this test changed");
}

/// Only a cut whose tool stands upright in the frame of the record is made there, and not
/// the cuts of the setup that asks.
#[test]
fn only_an_upright_cut_comes_into_the_record() {
    let level = [feed([0.0, 0.0, 4.0], [9.0, 0.0, 4.0])];
    let flat = turn(0.0, 0.0);
    assert_eq!(count(&[turn(0.0, 30.0)], &level), 1, "the setup that asks is the turned one");
    assert_eq!(count(&[turn(0.0, 30.0), flat], &level), 2, "one turned setup between");
    assert_eq!(count(&[turn(0.0, 30.0), turn(0.0, 90.0), turn(0.0, 17.0), flat], &level), 4, "three of them");
    assert_eq!(count(&[turn(10.0, 0.0), flat], &level), 1, "it leans");
    assert_eq!(count(&[turn(180.0, 30.0), flat], &level), 1, "from below");
    assert_eq!(count(&[turn(10.0, 0.0), turn(-10.0, 0.0), flat], &level), 2, "it leans, and the next one is upright again");
    let posed = Move { axis: Some([0.6, 0.0, 0.8]), ..level[0] };
    assert_eq!(count(&[turn(0.0, 30.0), flat], &[level[0], posed]), 1, "a leaning move");
    assert_eq!(count(&[turn(0.0, 30.0), flat], &[Move { rotary: Some(20.0), ..level[0] }]), 1, "a rotary move");
}

/// The lean at the end of one operation can hold for the next one, which states no axis. So
/// the operations after it in that setup are left out too, and the ones before it are not.
#[test]
fn a_lean_holds_for_the_operations_after_it() {
    let level = feed([0.0, 0.0, 4.0], [9.0, 0.0, 4.0]);
    let away = Move { axis: Some([0.6, 0.0, 0.8]), ..Move::new(MoveKind::Rapid, level.to, Point3::new(9.0, 0.0, 50.0), None) };
    let of = |ops: &[&[Move]]| {
        let mut c = chain(&[turn(0.0, 30.0), turn(0.0, 0.0)], &[level]);
        c.segments[1].ops = ops.iter().map(|m| cut(m.to_vec())).collect();
        in_record(&c)
    };
    assert_eq!(of(&[&[level], &[level]]), 3, "no lean");
    assert_eq!(of(&[&[level], &[level, away]]), 2, "the lean comes last");
    assert_eq!(of(&[&[level, away], &[level]]), 1, "the lean comes first");
}
