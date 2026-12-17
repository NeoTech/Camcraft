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
use std::f64::consts::TAU;

/// Two arc centres closer than this (mm) are one hole.
const SAME_CENTRE: f64 = 1e-3;
/// Arc radii closer than this (mm) are one circle.
const SAME_RADIUS: f64 = 1e-6;
/// Slack (rad) on the full turn.
const TURN_EPS: f64 = 1e-6;

/// One milled round hole: its centre, its radius, and the deepest plane
/// at which the cutter covered the entire outermost circle.
pub(crate) struct Opened {
    pub(crate) at: Point2,
    pub(crate) radius: f64,
    pub(crate) tip: f64,
}

/// One cutting XY arc: centre, radius, swept angle, highest Z.
struct Turn {
    c: Point2,
    r: f64,
    start: f64,
    sweep: f64,
    z: f64,
}

/// The XY arc of a cutting move; a closed circle sweeps a full turn.
fn turn(m: &Move) -> Option<Turn> {
    let arc = m.arc.filter(|a| a.plane == ArcPlane::Xy)?;
    if m.kind == MoveKind::Rapid || !m.from.z.is_finite() || !m.to.z.is_finite() {
        return None;
    }
    let closed = m.to.x == m.from.x && m.to.y == m.from.y;
    let (r, sweep) = if closed {
        (
            (m.from.x - arc.center.x).hypot(m.from.y - arc.center.y),
            TAU,
        )
    } else {
        arc.radius_sweep(m.from, m.to)
    };
    // Express either cutting direction as an increasing angular interval.
    let p = if arc.ccw { m.from } else { m.to };
    let start = (p.y - arc.center.y)
        .atan2(p.x - arc.center.x)
        .rem_euclid(TAU);
    // A descending arc covers its entire interval only down to its
    // shallower endpoint. The finishing lap reaches the bore floor.
    let z = m.from.z.max(m.to.z);
    (r.is_finite()
        && r > 0.0
        && sweep.is_finite()
        && sweep > 0.0
        && start.is_finite()
        && arc.center.x.is_finite()
        && arc.center.y.is_finite())
    .then_some(Turn {
        c: arc.center,
        r,
        start,
        sweep,
        z,
    })
}

/// Split at zero and measure the union. Retracing an arc contributes no
/// new coverage, even when the cutter traverses it in reverse.
fn full_turn<'a>(rim: impl Iterator<Item = &'a Turn>) -> bool {
    let mut spans = Vec::new();
    for t in rim {
        let end = t.start + t.sweep;
        spans.push((t.start, end.min(TAU)));
        if end > TAU {
            spans.push((0.0, end - TAU));
        }
    }
    spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut covered_to = 0.0_f64;
    let mut missing = 0.0;
    for (a, b) in spans {
        missing += (a - covered_to).max(0.0);
        covered_to = covered_to.max(b);
    }
    missing + (TAU - covered_to) <= TURN_EPS
}

/// Coverage increases monotonically toward the top. Find the deepest
/// complete rim, without lending a shallow lap's width to a deeper
/// partial turn. A helical pass contributes each completed arc.
fn full_depth(mut rim: Vec<&Turn>) -> Option<f64> {
    rim.sort_unstable_by(|a, b| a.z.total_cmp(&b.z));
    let first = rim.partition_point(|t| {
        let n = rim.partition_point(|arc| arc.z <= t.z);
        !full_turn(rim[..n].iter().copied())
    });
    rim.get(first).map(|t| t.z)
}

/// Every round hole the milling operations ahead opened.
pub(crate) fn opened(milled: &[MilledAhead]) -> Vec<Opened> {
    let mut out = Vec::new();
    for op in milled
        .iter()
        .filter(|op| op.flat && op.radius.is_finite() && op.radius > 0.0)
    {
        let turns: Vec<Turn> = op.moves.iter().filter_map(turn).collect();
        let mut centres: Vec<Point2> = Vec::new();
        for t in &turns {
            if !centres
                .iter()
                .any(|c| (c.x - t.c.x).hypot(c.y - t.c.y) <= SAME_CENTRE)
            {
                centres.push(t.c);
            }
        }
        for c in centres {
            let about = || {
                turns
                    .iter()
                    .filter(|t| (c.x - t.c.x).hypot(c.y - t.c.y) <= SAME_CENTRE)
            };
            let outer = about().map(|t| t.r).fold(0.0_f64, f64::max);
            let rim = about().filter(|t| t.r >= outer - SAME_RADIUS).collect();
            if let Some(tip) = full_depth(rim)
                && (outer + op.radius).is_finite()
            {
                // `+ 0.0`: a centre of -0.0 is named as 0.000.
                out.push(Opened {
                    at: Point2::new(c.x + 0.0, c.y + 0.0),
                    radius: outer + op.radius,
                    tip,
                });
            }
        }
    }
    out
}
