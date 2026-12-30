//! #4095: the time estimate of a deep cycle that states the pecking group. Its chain feeds
//! the advance stop and each chip-break hop, so none of it is the rapid re-approach of a G83.
//!
//! Provenance: our own test of `tool_list::tally`; G83 is the RS-274 deep-hole peck cycle.

use super::tally;
use crate::cl::{Cycle, CycleKind, DeepPeck, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;

fn at(z: f64) -> Point3 {
    Point3::new(0.0, 0.0, z)
}

fn mv(kind: MoveKind, from: f64, to: f64, feed: Option<f64>) -> Move {
    Move::new(kind, at(from), at(to), feed)
}

fn group() -> DeepPeck {
    DeepPeck {
        decrement: 0.0,
        min_peck: 0.0,
        chip_break_depth: 0.0,
        chip_break_retract: 0.0,
        advance_stop: 1.0,
        start_depth: 0.0,
        preposition_feed: None,
    }
}

fn cycle(deep: Option<DeepPeck>) -> Cycle {
    Cycle { kind: CycleKind::Deep, xy: Point2::new(0.0, 0.0), r_z: 0.0, bottom_z: -10.0, entry_z: 0.0, peck: 5.0, dwell: 0.0, first_move: 0, deep, chip_break: Default::default() }
}

#[test]
fn the_feed_travel_of_a_chain_with_the_group_is_counted_whole() {
    // Plunge 0 to -5 (5 mm), out to R, rapid down to the advance stop -4, feed -4 to -10 (6 mm).
    let moves = [
        mv(MoveKind::Plunge, 0.0, -5.0, Some(100.0)),
        mv(MoveKind::Rapid, -5.0, 0.0, None),
        mv(MoveKind::Rapid, 0.0, -4.0, None),
        mv(MoveKind::Plunge, -4.0, -10.0, Some(100.0)),
    ];
    let (cut, rapid, secs, _) = tally(&moves, &[cycle(Some(group()))]);
    assert!((cut - 11.0).abs() < 1e-9, "the fed advance stop is feed: {cut}");
    assert!((rapid - 9.0).abs() < 1e-9, "{rapid}");
    assert!((secs - 6.6).abs() < 1e-9, "11 mm at 100 mm/min: {secs}");
}

#[test]
fn a_plain_g83_keeps_its_rapid_re_approach() {
    // The chain of the plain Deep cycle feeds every peck from R; the control re-approaches at rapid.
    let moves = [
        mv(MoveKind::Plunge, 0.0, -5.0, Some(100.0)),
        mv(MoveKind::Rapid, -5.0, 0.0, None),
        mv(MoveKind::Plunge, 0.0, -10.0, Some(100.0)),
    ];
    let (cut, _, _, _) = tally(&moves, &[cycle(None)]);
    assert!((cut - 10.0).abs() < 1e-9, "{cut}");
}

/// #9295: a Deep hole right before a hole with a stated chip-break retract on the same axis posts
/// as the plain moves of its chain, so its re-approach is fed and is counted as feed. With none
/// stated, or on another axis, the control makes the G83 and re-approaches at rapid.
#[test]
fn a_deep_hole_that_posts_as_plain_moves_feeds_its_re_approach() {
    let moves = [
        mv(MoveKind::Plunge, 0.0, -5.0, Some(100.0)),
        mv(MoveKind::Rapid, -5.0, 0.0, None),
        mv(MoveKind::Plunge, 0.0, -10.0, Some(100.0)),
        mv(MoveKind::Rapid, -10.0, 0.0, None),
        mv(MoveKind::Plunge, 0.0, -3.0, Some(100.0)),
    ];
    let cut = |x: f64, retract: Option<f64>| {
        let peck = Cycle { kind: CycleKind::Peck, xy: Point2::new(x, 0.0), bottom_z: -3.0, first_move: 4, chip_break: crate::cl::ChipBreak { retract }, ..cycle(None) };
        tally(&moves, &[cycle(None), peck]).0
    };
    assert!((cut(0.0, Some(0.2)) - 18.0).abs() < 1e-9, "5 + 10 + 3 mm fed: {}", cut(0.0, Some(0.2)));
    assert!((cut(0.0, None) - 13.0).abs() < 1e-9, "none stated: {}", cut(0.0, None));
    assert!((cut(20.0, Some(0.2)) - 13.0).abs() < 1e-9, "another axis: {}", cut(20.0, Some(0.2)));
}
