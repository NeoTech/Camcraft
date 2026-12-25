//! #8658: the flat turn of an extra pass's helix is flown where the helix
//! lands, in the helix's own sense, and the tool never flies back over
//! the "Do not touch" box to fly it.
//!
//! Provenance: the input of issue #8658, our own test; no vendor material.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{Lead, contour_avoid};

use super::{R, STEP, assert_safe, item, params, places, square};

/// The flat turns of a path: each the index of its first arc. A flat turn
/// is two flat XY feed arcs at one Z about one centre that close on the
/// point where the first one starts.
fn flat_turns(t: &Toolpath) -> Vec<usize> {
    let flat = |m: &Move| m.kind == MoveKind::Feed && m.from.z == m.to.z && m.arc.is_some_and(|a| a.plane.is_xy());
    let m = &t.moves;
    (1..m.len().saturating_sub(1))
        .filter(|&i| flat(&m[i]) && flat(&m[i + 1]) && m[i].arc.map(|a| a.center) == m[i + 1].arc.map(|a| a.center))
        .filter(|&i| m[i + 1].to == m[i].from)
        .collect()
}

/// The helix arc that lands where the flat turn at `i` starts, at its Z.
fn lands(m: &Move, at: &Move) -> bool {
    m.kind == MoveKind::Feed && m.to == at.from && m.from.z > m.to.z && m.arc.is_some_and(|a| a.plane.is_xy())
}

/// The moves that come within the tool radius and the clearance of the
/// box at `(x, y)` (4 mm square), at any height: the air the tool flies
/// over the item.
fn over_item(t: &Toolpath, x: f64, y: f64) -> usize {
    let reach = R + 0.5;
    let near = |px: f64, py: f64| {
        let dx = (x - px).max(px - (x + 4.0)).max(0.0);
        let dy = (y - py).max(py - (y + 4.0)).max(0.0);
        dx.hypot(dy) <= reach
    };
    let comes = |m: &Move| {
        m.segments3(0.01).into_iter().any(|(a, b)| {
            let n = ((b.x - a.x).hypot(b.y - a.y) / 0.1).ceil().max(1.0) as usize;
            (0..=n).any(|k| {
                let s = k as f64 / n as f64;
                near(a.x + s * (b.x - a.x), a.y + s * (b.y - a.y))
            })
        })
    };
    t.moves.iter().filter(|m| comes(m)).count()
}

/// The issue's case where the pass has gone on from its orbit to the
/// lead-in before the turn: the flat turn once flew back over the box
/// to the orbit (two more crossings than main, #8807's review). Now it
/// directly follows the helix's landing, and the path crosses the box
/// as often as with no flat turn.
#[test]
fn the_flat_turn_follows_the_helix_landing_with_no_flight_back_over_the_box() {
    for (radius, level) in [(10.0, Link::Clearance), (10.0, Link::Retract), (6.0, Link::Clearance)] {
        let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, level);
        p.helix_radius = radius;
        let (x, y) = (-5.0, -13.0);
        let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("the helix with a straight lead");
        let what = format!("radius {radius}, {level:?}");
        assert_safe(&t, STEP, &what);
        let turns = flat_turns(&t);
        assert!(!turns.is_empty(), "{what}: the extra pass has its flat turn");
        for &i in &turns {
            assert!(lands(&t.moves[i - 1], &t.moves[i]), "{what}: the flat turn at move {i} follows its helix's landing");
        }
        let mut cut = t.clone();
        for &i in turns.iter().rev() {
            cut.moves.drain(i..i + 2);
        }
        assert!(cut.is_chained(), "{what}: the turns stand in the chain where the tool already was");
        let crossed = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count();
        assert_eq!(crossed(&t), crossed(&cut), "{what}: the flat turn adds no rapid");
        assert_eq!(over_item(&t, x, y), over_item(&cut, x, y), "{what}: the flat turn adds no move over the box");
    }
}

/// The flat turn runs in the helix's own sense, climb or conventional,
/// with the helix clockwise or not, and with the box at each place.
#[test]
fn the_flat_turn_runs_in_the_sense_of_its_helix() {
    for helix_cw in [false, true] {
        let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, Link::Clearance);
        p.helix_radius = 10.0;
        p.links.approach.helix_cw = helix_cw;
        let mut seen = 0;
        for (x, y) in places() {
            let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("a path at each place");
            for i in flat_turns(&t) {
                let (helix, turn) = (&t.moves[i - 1], &t.moves[i]);
                let sense = |m: &Move| m.arc.map(|a| a.ccw);
                assert_eq!(sense(helix), Some(!helix_cw), "({x}, {y}): the helix keeps its own sense");
                assert_eq!(sense(turn), sense(helix), "({x}, {y}), cw {helix_cw}: move {i} turns against its helix");
                assert_eq!(sense(&t.moves[i + 1]), sense(helix), "({x}, {y}), cw {helix_cw}: move {} turns against its helix", i + 1);
                seen += 1;
            }
        }
        assert!(seen > 0, "cw {helix_cw}: some place has a flat turn");
    }
}
