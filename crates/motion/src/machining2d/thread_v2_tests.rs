//! The laws of the V2 Thread (#4890): each hand, sense, tool and count of
//! starts cuts the whole thread on one groove; the judge refuses a path with
//! one wrong move; the feed is the feed of the tooth; the contact angle is the
//! one of the circle geometry; and what cannot be cut is refused by name.
//! Provenance: our own tests; the angle is the law of cosines.

use std::f64::consts::PI;

use super::super::super::thread_tests::params;
use super::super::{ThreadHole, ThreadParams, thread_mill};
use super::{V2_THREAD, check, thread_v2};
use crate::cl::{MoveKind, ThreadHand, Toolpath};
use crate::geo2d::Point2;

fn floor(p: &ThreadParams) -> f64 {
    p.holes[0].floor_z
}

/// The largest distance of the crest from the axis (a hole), or the smallest
/// one (a boss).
fn reach(p: &ThreadParams, path: &Toolpath) -> f64 {
    let (c, r) = (p.holes[0].xy, 0.5 * p.tool_diameter);
    let far = path.moves.iter().filter(|m| m.arc.is_some()).map(|m| (m.to.x - c.x).hypot(m.to.y - c.y));
    if p.external { far.fold(f64::MAX, f64::min) - r } else { far.fold(0.0, f64::max) + r }
}

#[test]
fn each_hand_sense_tool_and_start_cuts_the_whole_thread_of_the_old_planner() {
    let mut read = 0;
    for (external, climb, rows, starts, reverse) in (0..2 * 2 * 2 * 3 * 2).map(|i| (i % 2 == 1, i / 2 % 2 == 1, [1, 4][i / 4 % 2], [1, 2, 3][i / 8 % 3], i / 24 == 1)) {
        for hand in ThreadHand::ALL {
            let mut p = params(rows, external, hand, climb);
            (p.passes.starts, p.passes.spindle_reverse, p.passes.cutter_left) = (starts, reverse, reverse);
            // A steep lead beside a boss is refused by the old planner too.
            let Ok(old) = thread_mill(&p) else {
                assert!(external && starts > 1, "{external} {rows} {starts}");
                assert!(thread_v2(&p).is_err());
                continue;
            };
            let path = thread_v2(&p).unwrap_or_else(|e| panic!("{external} {climb} {rows} {starts} {hand:?}: {e:?}"));
            read += 1;
            assert!((reach(&p, &path) - reach(&p, &old)).abs() < 1e-5, "the depth of the thread");
            let c = p.holes[0].xy;
            for m in path.moves.iter().filter(|m| m.arc.is_some_and(|a| (a.center.x - c.x).hypot(a.center.y - c.y) < 1e-9) && m.from.z != m.to.z) {
                assert_eq!(ThreadHand::of_move(m), Some(hand), "{m:?}");
                assert_eq!(m.arc.map(|a| a.ccw), Some(p.ccw()));
            }
            let low = path.moves.iter().map(|m| m.to.z).fold(f64::MAX, f64::min);
            assert!((low - floor(&p)).abs() < 0.2 * p.lead() && low >= floor(&p) - 1e-6, "{low}");
        }
    }
    assert!(read >= 64, "only {read} threads were read");
}

#[test]
fn the_judge_refuses_a_path_with_one_wrong_move() {
    for external in [false, true] {
        let p = params(1, external, ThreadHand::Right, true);
        let path = thread_v2(&p).expect("a thread");
        let judge = |path: &Toolpath| check::holds(path, &p, &p.holes[0], floor(&p)).map_err(|e| format!("{e:?}"));
        judge(&path).expect("the path as made");
        let c = p.holes[0].xy;
        let deepest = path.moves.iter().rposition(|m| m.arc.is_some_and(|a| (a.center.x - c.x).abs() < 1e-9 && (a.center.y - c.y).abs() < 1e-9)).expect("a half turn");
        let wrong = |edit: &dyn Fn(&mut Toolpath), want: &str| {
            let mut bad = path.clone();
            edit(&mut bad);
            let e = judge(&bad).expect_err(want);
            assert!(e.contains(want) && e.contains(V2_THREAD), "{external}: {e}");
        };
        wrong(&|t| t.moves[deepest].to.z += 0.1, "leaves its groove");
        wrong(&|t| t.moves[deepest].to.z = floor(&p) - 1.0, "below the floor");
        wrong(&|t| t.moves[deepest - 2].kind = MoveKind::Rapid, "a rapid goes below the top");
        wrong(&|t| t.moves[deepest].arc = None, "a straight move cuts the wall");
        wrong(&|t| { t.moves.remove(deepest - 2); }, "is not cut to its depth");
        // A tool that is 0.1 mm larger goes past the depth of the thread.
        let wide = ThreadParams { tool_diameter: p.tool_diameter + 0.1, ..p.clone() };
        let e = check::holds(&path, &wide, &p.holes[0], floor(&p)).expect_err("too deep");
        assert!(format!("{e:?}").contains("past the depth"), "{e:?}");
        // The path of a right-hand thread is no left-hand thread.
        let left = ThreadParams { hand: ThreadHand::Left, ..p.clone() };
        let e = check::holds(&path, &left, &p.holes[0], floor(&p)).expect_err("the other hand");
        assert!(format!("{e:?}").contains("leaves its groove"), "{e:?}");
    }
}

#[test]
fn the_tooth_never_goes_faster_than_the_stated_feed() {
    for external in [false, true] {
        let p = params(4, external, ThreadHand::Right, true);
        let (c, r) = (p.holes[0].xy, 0.5 * p.tool_diameter);
        let mut top = 0.0_f64;
        for m in thread_v2(&p).expect("a thread").moves.iter().filter(|m| m.arc.is_some()) {
            let a = m.arc.expect("an arc").center;
            let radius = (m.to.x - a.x).hypot(m.to.y - a.y);
            // The cutting point of the rim: inside the circle of a boss,
            // outside each other circle.
            let edge = if external && (a.x - c.x).hypot(a.y - c.y) < 1e-9 { radius - r } else { radius + r };
            top = top.max(m.feed.expect("a feed") * edge / radius);
        }
        assert!(top <= p.feed + 0.01 && top > p.feed - 0.01, "{external}: {top}");
    }
}

#[test]
fn the_contact_angle_is_the_one_of_the_circles_and_the_path_states_it() {
    for external in [false, true] {
        for tool in [6.0, 9.0] {
            let p = ThreadParams { tool_diameter: tool, ..params(4, external, ThreadHand::Right, true) };
            let (r, wall) = (0.5 * tool, p.holes[0].radius);
            let mut before = 0.0;
            let mut want = 0.0_f64;
            for d in p.passes.depths(p.depth(), p.infeed) {
                // The rim meets the wall that the last pass left: the law of
                // cosines, from the point of the rim that is deepest.
                let (rho, old) = if external { (wall + r - d, wall - before) } else { (wall - r + d, wall + before) };
                let cos = (old * old - rho * rho - r * r) / (2.0 * rho * r) * if external { -1.0 } else { 1.0 };
                want = want.max(cos.acos() * 180.0 / PI);
                before = d;
            }
            let path = thread_v2(&p).expect("a thread");
            let (entry, cut) = check::contact(&path, &p, &p.holes[0]).expect("read");
            assert!((cut - want).abs() < 4.0, "{external} {tool}: read {cut}, geometry {want}");
            assert!(entry > 0.0 && entry <= 180.0, "{entry}");
            assert!(path.notes.iter().any(|n| n.contains(&format!("{cut:.1} deg of tool contact"))), "{:?}", path.notes);
        }
    }
}

#[test]
fn each_pass_is_at_most_the_infeed_deeper_and_the_allowance_stays() {
    for external in [false, true] {
        let mut p = params(1, external, ThreadHand::Right, true);
        (p.passes.allowance, p.passes.spring) = (0.05, 1);
        let c = p.holes[0].xy;
        let mut deep: Vec<f64> = Vec::new();
        for m in thread_v2(&p).expect("a thread").moves.iter().filter(|m| m.arc.is_some_and(|a| (a.center.x - c.x).hypot(a.center.y - c.y) < 1e-9)) {
            let far = (m.to.x - c.x).hypot(m.to.y - c.y);
            let d = if external { p.holes[0].radius + 3.0 - far } else { far + 3.0 - p.holes[0].radius };
            assert!(d - deep.last().copied().unwrap_or(0.0) <= p.infeed + 1e-5, "{external}: {d} after {deep:?}");
            deep.push(d);
        }
        assert!((deep.last().expect("cuts") - (p.depth() - 0.05)).abs() < 1e-5);
    }
}

#[test]
fn a_through_hole_runs_out_and_two_features_link_above_them() {
    let mut p = params(1, false, ThreadHand::Right, true);
    p.holes[0].through = true;
    p.holes.push(ThreadHole { xy: Point2::new(40.0, 20.0), ..p.holes[0] });
    p.retract_z = Some(6.0);
    let path = thread_v2(&p).expect("two threads");
    let low = path.moves.iter().map(|m| m.to.z).fold(f64::MAX, f64::min);
    assert!((low - (floor(&p) - p.pitch)).abs() < 1e-6, "one pitch past the exit: {low}");
    let across = path.moves.iter().find(|m| (m.to.x - m.from.x).abs() > 25.0 && m.from.x > 5.0).expect("the link");
    assert_eq!((across.kind, across.from.z, across.to.z), (MoveKind::Rapid, 6.0, 6.0));
    p.through_run = Some(0.0);
    let low = thread_v2(&p).expect("no run").moves.iter().map(|m| m.to.z).fold(f64::MAX, f64::min);
    assert!((low - floor(&p)).abs() < 1e-6, "{low}");
}

#[test]
fn what_cannot_be_cut_is_refused_by_name() {
    let base = params(1, false, ThreadHand::Right, true);
    let low = ThreadParams { retract_z: Some(0.5), ..base.clone() };
    let e = format!("{:?}", thread_v2(&low).expect_err("the run-out"));
    assert!(e.contains(V2_THREAD) && e.contains("above the 0.5 mm retract plane"), "{e}");
    let long = ThreadParams { pitch: 0.0005, infeed: 0.0001, ..base.clone() };
    let e = format!("{:?}", thread_v2(&long).expect_err("the turns"));
    assert!(e.contains("more turns than the planner makes"), "{e}");
    let wide = ThreadParams { tool_diameter: 10.0, ..base };
    assert!(format!("{:?}", thread_v2(&wide).expect_err("no air")).contains("has no air to enter"));
}
