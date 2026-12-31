//! Which open chains and lost pieces of a drawing are an outline with a fault (#10249), and so
//! say that something stands there. The others are open lines: a centre line, a dimension line, a
//! line to engrave.
//!
//! - Pieces that go round, a closed chain that crosses itself too, are an outline: a loop is left
//!   when each free end that leads nowhere is taken off (`broken_graph`). A free end that stops
//!   within 1 mm of the next end leads on, over layers too, and within 5 mm when the two ends point
//!   at each other. Its own line must be 3 times as long as the gap, and 10 times when it only goes
//!   past the end of the other line. Two straight strokes that meet (an arrowhead) are never
//!   closed, and two lines side by side (a hatch) do not lead to each other.
//! - One open chain with a wider gap is an outline when it turns through a half turn or more, and
//!   its ends stand nearer to each other than half of its length.
//!
//! All pieces that are joined to such a loop belong to the outline. The gaps are closed with
//! straight bridges, and each bridge is a line of the outline too.
//!
//! Provenance: our own reading of the chainer's joints (degree count, removal of leaves: any graph
//! text); no vendor material.

use super::broken_graph::Graph;
use super::curve::{Piece, Shape, cross, dist, dot, sub};
use super::{ChainError, ChainId, ChainSegment, SketchChains, chain_length, sample_segments};
use crate::drawing::LayeredEntity as LayeredPrimitive;
use crate::geo2d::Point2;
use std::f64::consts::PI;

/// The gap of one open chain, as a part of its length.
const GAP: f64 = 0.5;
/// What a half turn may lack: the ends of a drawn line are not exact (radians).
const TURN: f64 = 0.02;

/// Why an outline is no clean closed chain.
#[derive(Clone, Debug, PartialEq)]
pub enum BrokenBy {
    /// It is open between these two points.
    Gap(Point2, Point2),
    /// Its lines are on two or more layers.
    Layers,
    /// The chainer could not chain it.
    Lost(ChainError),
}

/// Lines of a [`BrokenOutline`] that hang together: one open chain, or lost pieces.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Part {
    pub chain: Option<ChainId>,
    pub walks: Vec<Vec<ChainSegment>>,
}

/// An outline of the drawing that is no clean closed chain.
#[derive(Clone, Debug, PartialEq)]
pub struct BrokenOutline {
    pub layer: String,
    /// The place of the fault, in millimetres.
    pub at: Point2,
    pub by: BrokenBy,
    pub(super) parts: Vec<Part>,
    pub(super) bridges: Vec<(Point2, Point2)>,
}

impl BrokenOutline {
    /// The lines of the outline as chords (see [`sample_segments`] for `tol`), its bridges too. A
    /// chain that `skip` names is left out, and then the bridges are.
    #[must_use]
    pub fn lines(&self, tol: f64, skip: impl Fn(ChainId) -> bool) -> Vec<Vec<Point2>> {
        let kept = |p: &&Part| !p.chain.is_some_and(&skip);
        let walks = self.parts.iter().filter(kept).flat_map(|p| &p.walks);
        let mut out: Vec<Vec<Point2>> = walks.map(|w| sample_segments(w, false, tol)).collect();
        if self.parts.iter().all(|p| kept(&p)) {
            out.extend(self.bridges.iter().map(|&(a, b)| vec![a, b]));
        }
        out.retain(|line| line.len() > 1);
        out
    }

    /// How far the chords of [`Self::lines`] stand from the drawn curves, in mm.
    #[must_use]
    pub fn chord_error(&self, tol: f64) -> f64 {
        super::sample::chord_error(self.parts.iter().flat_map(|p| &p.walks).flatten(), tol)
    }
}

/// The broken outlines of `chains`, which `chain` made of `primitives` with `tol`. `Err` only over
/// the work limit, or for primitives that `chain` refuses too.
pub fn broken_outlines(
    primitives: &[LayeredPrimitive],
    chains: &SketchChains,
    tol: f64,
) -> Result<Vec<BrokenOutline>, ChainError> {
    let mut graph = Graph::default();
    for open in &chains.open {
        let part = Part { chain: Some(open.id), walks: vec![open.segments.clone()] };
        graph.add(&open.layer, None, part)?;
    }
    for lost in &chains.rejected {
        // A repeat is kept one time, and the others go round nothing.
        let (ChainError::Branch { at, .. } | ChainError::SelfCrossing { at }) = lost.error else { continue };
        let known = lost.primitives.iter().filter_map(|&i| Some((i, primitives.get(i)?)));
        let walks = known.map(|(i, p)| Ok(vec![drawn(i, &Piece::from_primitive(i, &p.primitive)?)]));
        let part = Part { chain: None, walks: walks.collect::<Result<_, ChainError>>()? };
        graph.add(&lost.layer, Some((at, &lost.error)), part)?;
    }
    graph.read(tol)
}

/// `piece` as it is drawn.
fn drawn(primitive: usize, piece: &Piece) -> ChainSegment {
    ChainSegment { primitive, curve: piece.oriented(), reversed: false, start: piece.a, end: piece.b }
}

/// The ways that `piece` goes at its start and at its end.
pub(super) fn headings(piece: &Piece) -> (Point2, Point2) {
    let Shape::Arc { center, sweep, .. } = piece.shape else {
        return (sub(piece.b, piece.a), sub(piece.b, piece.a));
    };
    let across = |p: Point2| {
        let u = sub(p, center);
        if sweep < 0.0 { Point2::new(u.y, -u.x) } else { Point2::new(-u.y, u.x) }
    };
    (across(piece.a), across(piece.b))
}

/// The gap of one open chain that goes round far enough to be an outline.
pub(super) fn wide_gap(walk: &[ChainSegment]) -> Option<(Point2, Point2)> {
    let (first, last) = (walk.first()?, walk.last()?);
    if dist(first.start, last.end) > GAP * chain_length(walk) {
        return None;
    }
    let mut turn = 0.0;
    let mut before: Option<Point2> = None;
    for s in walk {
        let piece = Piece::from_primitive(s.primitive, &s.curve).ok()?;
        let (into, out) = headings(&piece);
        let sweep = if let Shape::Arc { sweep, .. } = piece.shape { sweep } else { 0.0 };
        if let Some(u) = before {
            let corner = cross(u, into).atan2(dot(u, into));
            // A line that goes straight back turns to no side.
            turn += if corner.abs() > PI - 1e-6 { 0.0 } else { corner };
        }
        turn += sweep;
        before = Some(out);
    }
    (turn.abs() >= PI - TURN).then_some((first.start, last.end))
}
