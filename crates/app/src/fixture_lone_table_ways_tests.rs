//! #9868: the ways that a lone rotary table turns in one move, by the post
//! gate's own law (`fixture_struck::op_hits`). A lone B table that turns a
//! half turn or more is read on both ways round unless `rollover` is false,
//! as #9859 reads a table under a head. A lone A table that turns across A90
//! is read by its angle about X. A pose off the plane of the table by less
//! than half a step of the posted decimals is read as in it.
//! Provenance: the shipped 4-axis machine files and our own variants of them.

use super::tests::{FROM_PIVOT, TABLES, TIP, around, block_at, far, job, lean, refused, shipped, with};
use super::*;
use crate::cl::{Move, MoveKind};
use crate::fixture::FixtureBox;

type Hits = Result<Vec<usize>, String>;

/// Move 0 holds pose `from` on a short feed, move 1 (`kind`) turns to `to`.
fn turn(at: [f64; 3], from: [f64; 3], to: [f64; 3], kind: MoveKind, step: [f64; 3]) -> Toolpath {
    let p = |k: f64| Point3::new(at[0] + step[0] * k, at[1] + step[1] * k, at[2] + step[2] * k);
    Toolpath::new(vec![
        Move::new(MoveKind::Feed, p(0.0), p(1.0), Some(500.0)).with_axis(from),
        Move::new(kind, p(1.0), p(2.0), Some(500.0)).with_axis(to),
    ])
}

fn hits((world, op): &(World, Operation), path: &Toolpath, fixed: &[FixtureBox]) -> Hits {
    let ws = crate::fixture_struck::op_hits(world, op, path, &[], fixed, &[])?;
    Ok(ws.iter().filter_map(|w| match w {
        crate::verify::Warning::FixtureHit { at, .. } => Some(*at),
        _ => None,
    }).collect())
}

/// The tool axis of a B table at `b` degrees about +Y.
fn b_lean(b: f64) -> [f64; 3] {
    let b = b.to_radians();
    [b.sin(), 0.0, b.cos()]
}

/// The tip, 100 mm above the line of the B table in the frame of the part.
const B_TIP: [f64; 3] = [-FROM_PIVOT[0], 20.0, 100.0 - FROM_PIVOT[2]];

/// A 4 mm block on the cutter where the table puts the tip at B0, and the
/// one where it puts it at B180 (the tip turned a half turn about the line).
fn b_blocks() -> [FixtureBox; 2] {
    let (x, y) = (B_TIP[0], B_TIP[1] + 0.5);
    [around(x, y, B_TIP[2] + 5.0), around(x, y, -100.0 - FROM_PIVOT[2] + 5.0)]
}

fn lone_b(rollover: Option<bool>, turns_part: Option<bool>) -> Machine {
    with(shipped(TABLES[1]), |a| {
        (a.name, a.axis, a.rollover, a.travel, a.turns_part) = ("B".into(), Some([0.0, 1.0, 0.0]), rollover, None, turns_part);
    })
}

/// Point 1 (5086285444): B120 to B-120. The letters run through B0; a control
/// that wraps the table can take the way through B180.
#[test]
fn a_lone_b_table_that_turns_a_half_turn_is_read_on_both_ways_unless_rollover_is_false() {
    let [at_b0, at_b180] = b_blocks();
    for kind in [MoveKind::Feed, MoveKind::Rapid] {
        let path = turn(B_TIP, b_lean(120.0), b_lean(-120.0), kind, [0.0, 0.5, 0.0]);
        for rollover in [Some(true), None, Some(false)] {
            let job = job(&lone_b(rollover, Some(true)), FROM_PIVOT);
            let row = format!("{kind:?}, rollover {rollover:?}");
            assert_eq!(hits(&job, &path, &[far()]), Ok(vec![]), "{row}: clear");
            assert_eq!(hits(&job, &path, &[at_b0]), Ok(vec![1]), "{row}: the way through B0");
            let other = if rollover == Some(false) { vec![] } else { vec![1] };
            assert_eq!(hits(&job, &path, &[at_b180]), Ok(other), "{row}: the way through B180");
        }
    }
}

/// A lone B that does not state what it turns: the reading as a table has the
/// strike on the way through B180, the reading as a head does not.
#[test]
fn a_lone_b_that_does_not_state_what_it_turns_reads_the_other_way_as_a_table() {
    let path = turn(B_TIP, b_lean(120.0), b_lean(-120.0), MoveKind::Feed, [0.0, 0.5, 0.0]);
    let job = job(&lone_b(None, None), FROM_PIVOT);
    let said = hits(&job, &path, &[b_blocks()[1]]).map(|h| h.len());
    refused(said, &["does not state whether its rotary B turns the part or tilts the head"]);
    assert_eq!(hits(&job, &path, &[far()]), Ok(vec![]), "clear in both cases");
}

/// The rows of a turn across the horizontal: (from, to, the angle between).
const ACROSS: [(f64, f64, f64); 4] = [(89.0, 91.0, 90.0), (90.0, 91.0, 90.5), (90.0, 135.0, 112.5), (-89.0, -91.0, -90.0)];

/// Point 2 (5085884002): the table turns a little, and each pose stands
/// upright on it. The letters jump from B0 to B180 there.
#[test]
fn a_turn_across_a90_is_walked_by_its_angle_about_the_line() {
    for name in TABLES {
        let job = job(&shipped(name), FROM_PIVOT);
        for kind in [MoveKind::Feed, MoveKind::Rapid] {
            for (from, to, mid) in ACROSS {
                let path = turn(TIP, lean(from), lean(to), kind, [0.5, 0.0, 0.0]);
                let row = format!("{name}, {kind:?}, A{from} to A{to}");
                assert_eq!(hits(&job, &path, &[far()]), Ok(vec![]), "{row}: clear");
                let struck = hits(&job, &path, &[block_at(mid, FROM_PIVOT)]).unwrap_or_else(|e| panic!("{row}: {e}"));
                assert!(struck.contains(&1), "{row}: struck on the way, {struck:?}");
            }
        }
    }
}

/// Point 3 (5086285450): only a rapid has a pose that the table cannot stand
/// upright.
#[test]
fn a_rapid_alone_off_the_plane_of_the_table_is_refused_by_name() {
    let side = [0.5, 0.0, 0.75_f64.sqrt()];
    for name in TABLES {
        let job = job(&shipped(name), FROM_PIVOT);
        let path = turn(TIP, lean(30.0), side, MoveKind::Rapid, [0.5, 0.0, 0.0]);
        refused(hits(&job, &path, &[far()]).map(|h| h.len()), &["no turn about its line stands the tool of move 1 upright"]);
    }
}

/// Point 4 (5086285459): the report names the line that it cannot read.
#[test]
fn the_report_names_a_table_line_that_cannot_be_read() {
    let m = with(shipped(TABLES[1]), |a| a.axis = Some([0.0, 0.0, 1.0]));
    let (world, op) = job(&m, FROM_PIVOT);
    let why = not_measured(&world, &op, &turn(TIP, lean(90.0), lean(90.0), MoveKind::Feed, [0.5, 0.0, 0.0]));
    let text = format!(
        "a fixture that stands still is not judged: {} turns the part on A, and its line is vertical, and no turn about it stands a leaning tool upright",
        m.model
    );
    assert_eq!(why, Some(text));
}

/// #9823 (8187044022): a wall a little off the plane of the table posts as
/// A90.000. Half a step of the three decimals of the angle is the limit.
#[test]
fn a_pose_off_the_plane_by_less_than_half_a_posted_step_is_read_in_it() {
    let noisy = |x: f64| {
        let l = x.hypot(1.0);
        [x / l, -1.0 / l, 0.0]
    };
    for name in TABLES {
        let job = job(&shipped(name), FROM_PIVOT);
        for x in [1.5e-6, 3e-6, 8.6e-6, -8.6e-6] {
            let path = turn(TIP, noisy(x), noisy(x), MoveKind::Feed, [0.5, 0.0, 0.0]);
            assert_eq!(hits(&job, &path, &[far()]), Ok(vec![]), "{name}, x {x}: clear");
            assert_eq!(hits(&job, &path, &[block_at(90.0, FROM_PIVOT)]), Ok(vec![0, 1]), "{name}, x {x}: struck");
        }
        let path = turn(TIP, noisy(1e-4), noisy(1e-4), MoveKind::Feed, [0.5, 0.0, 0.0]);
        refused(hits(&job, &path, &[far()]).map(|h| h.len()), &["no turn about its line stands the tool of move 0 upright"]);
    }
}

/// The refusal names the way that the posted letters do not take.
#[test]
fn a_strike_on_the_other_way_of_a_lone_b_table_says_so() {
    let path = turn(B_TIP, b_lean(120.0), b_lean(-120.0), MoveKind::Feed, [0.0, 0.5, 0.0]);
    let (world, op) = job(&lone_b(None, Some(true)), FROM_PIVOT);
    let text = |clamp: FixtureBox| {
        let ws = crate::fixture_struck::op_hits(&world, &op, &path, &[], &[clamp], &[]).expect("judged");
        crate::fixture_struck::live_messages(&world, (None, &op), &path, op.setup.as_deref(), (&[], &[clamp]), &[], &ws)
    };
    let [at_b0, at_b180] = b_blocks();
    let note = "on the other way round of table B, not the posted one (if the control always turns B the posted way, state rollover false and the travel for B";
    let other = text(at_b180);
    assert!(other.len() == 1 && other[0].contains(note), "{other:?}");
    let posted = text(at_b0);
    assert!(posted.len() == 1 && !posted[0].contains("other way round"), "{posted:?}");
}
