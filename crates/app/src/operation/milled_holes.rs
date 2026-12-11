//! The round holes a milling operation ahead opened (#6483), as
//! candidates for the pre-drilled entry (#1449): a Bore or a Circular
//! cut with a flat end mill leaves a hole about the centre of its
//! outermost full circle, as wide as that circle's radius plus the
//! cutter's radius. The width is read from the operation's own cut moves
//! (the stated size the hole proof needs), never from the stock grid:
//! a grid cell cannot prove a width. The stock grid then proves that
//! the hole is open, in [`super::predrilled_entry::proved_holes`].
//!
//! A hole is read only where the cutter's centre went a full turn at the
//! outermost radius about one centre. A cut of chords, a part circle and
//! a straight plunge give no hole: nothing is guessed.
//!
//! Provenance: general machining practice (a start hole opened by helical
//! or circular interpolation with an end mill); the reading rule is our
//! own design. The issue's author read their own planner script as
//! design input. No vendor material consulted.

use crate::cl::{ArcPlane, Move, MoveKind};
use crate::geo2d::Point2;
use crate::rest::MilledAhead;

/// Two arc centres closer than this (mm) are one hole.
const SAME_CENTRE: f64 = 1e-3;
/// Arc radii closer than this (mm) are one circle.
const SAME_RADIUS: f64 = 1e-6;
/// Slack (rad) on the full turn.
const TURN_EPS: f64 = 1e-6;

/// One milled round hole: its centre, its radius, and the lowest point
/// of the cutter's tip on the outermost circle.
pub(super) struct Opened {
    pub(super) at: Point2,
    pub(super) radius: f64,
    pub(super) tip: f64,
}

/// One cutting XY arc: centre, radius, swept angle, lowest Z.
struct Turn {
    c: Point2,
    r: f64,
    sweep: f64,
    z: f64,
}

/// The XY arc of a cutting move; a closed circle sweeps a full turn.
fn turn(m: &Move) -> Option<Turn> {
    let arc = m.arc.filter(|a| a.plane == ArcPlane::Xy)?;
    if m.kind == MoveKind::Rapid {
        return None;
    }
    let closed = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-9;
    let (r, sweep) = if closed {
        ((m.from.x - arc.center.x).hypot(m.from.y - arc.center.y), std::f64::consts::TAU)
    } else {
        arc.radius_sweep(m.from, m.to)
    };
    let z = m.from.z.min(m.to.z);
    (r.is_finite() && r > 0.0 && sweep.is_finite() && sweep > 0.0 && z.is_finite() && arc.center.x.is_finite() && arc.center.y.is_finite())
        .then_some(Turn { c: arc.center, r, sweep, z })
}

/// Every round hole the milling operations ahead opened.
pub(super) fn opened(milled: &[MilledAhead]) -> Vec<Opened> {
    let mut out = Vec::new();
    for op in milled {
        let turns: Vec<Turn> = op.moves.iter().filter_map(turn).collect();
        let mut centres: Vec<Point2> = Vec::new();
        for t in &turns {
            if !centres.iter().any(|c| (c.x - t.c.x).hypot(c.y - t.c.y) <= SAME_CENTRE) {
                centres.push(t.c);
            }
        }
        for c in centres {
            let about = || turns.iter().filter(|t| (c.x - t.c.x).hypot(c.y - t.c.y) <= SAME_CENTRE);
            let outer = about().map(|t| t.r).fold(0.0_f64, f64::max);
            let rim = || about().filter(|t| t.r >= outer - SAME_RADIUS);
            let swept: f64 = rim().map(|t| t.sweep).sum();
            let tip = rim().map(|t| t.z).fold(f64::INFINITY, f64::min);
            if swept >= std::f64::consts::TAU - TURN_EPS && tip.is_finite() {
                // `+ 0.0`: a centre of -0.0 is named as 0.000.
                out.push(Opened { at: Point2::new(c.x + 0.0, c.y + 0.0), radius: outer + op.radius, tip });
            }
        }
    }
    out
}
