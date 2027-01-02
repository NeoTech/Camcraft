//! Nesting of already-chained closed loops placed into one shared 2D coordinate frame (#10512).
//!
//! Provenance: reuses this crate's own `crossing::search`, `nesting::containers` and `identity`
//! area math over analytic `Entity2D` segments without re-chaining primitives across drawings.
//! No vendor code or output was consulted.

use super::crossing::{Sealed, Search};
use super::curve::Piece;
use super::{
    Budget, ChainError, LoopRole, MAX_JOIN_TOLERANCE, MAX_PRIMITIVES, MIN_JOIN_TOLERANCE,
    WORK_LIMIT, crossing, nesting,
};
use crate::drawing::Entity2D;
use crate::geo2d::Point2;

/// Role and immediate container of a closed loop inside a shared-frame set of closed loops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombinedNesting {
    pub role: LoopRole,
    /// How many other closed loops contain this one.
    pub depth: usize,
    /// Index into the input slice of the innermost closed loop containing this one.
    pub parent: Option<usize>,
}

/// Why a closed loop has no safe nesting verdict in a shared-frame set of closed loops.
#[derive(Clone, Debug, PartialEq)]
pub enum CombinedNestError {
    SelfCrossing { at: Point2 },
    ZeroArea,
    /// This loop or one enclosing it crosses, touches, or overlaps loop `other`.
    Ambiguous { other: usize, at: Point2 },
}

fn loop_area(pieces: &[Piece]) -> f64 {
    let mut area = 0.0;
    for (i, piece) in pieces.iter().enumerate() {
        area += piece.area_term();
        if let Some(next) = pieces.get((i + 1) % pieces.len()) {
            area += 0.5 * (piece.b.x * next.a.y - piece.b.y * next.a.x);
        }
    }
    area.abs()
}

/// Read outer-vs-hole nesting over already-chained closed loops in one shared 2D frame (mm).
///
/// Primitives are never re-chained across loops, so identical loops or loops touching on the
/// same layer name are reported as [`CombinedNestError::Ambiguous`] instead of being merged or
/// deduplicated. Returns one entry per input loop, preserving order.
pub fn nest_loops(
    loops: &[Vec<Entity2D>],
    tol: f64,
) -> Result<Vec<Result<CombinedNesting, CombinedNestError>>, ChainError> {
    if !(tol.is_finite() && (MIN_JOIN_TOLERANCE..=MAX_JOIN_TOLERANCE).contains(&tol)) {
        return Err(ChainError::InvalidTolerance);
    }
    let total_pieces = loops.iter().try_fold(0usize, |acc, l| {
        acc.checked_add(l.len()).ok_or(ChainError::TooComplex)
    })?;
    if loops.len() > MAX_PRIMITIVES || total_pieces > MAX_PRIMITIVES {
        return Err(ChainError::TooComplex);
    }
    let mut budget = Budget(WORK_LIMIT);
    let mut extent = 0.0f64;
    let mut sealed = Vec::with_capacity(loops.len());
    let mut areas = Vec::with_capacity(loops.len());
    let mut prim_idx = 0usize;
    for curves in loops {
        let mut pieces = Vec::with_capacity(curves.len());
        for curve in curves {
            let piece = Piece::from_primitive(prim_idx, curve)?;
            prim_idx = prim_idx.saturating_add(1);
            let (lo, hi) = piece.bounds();
            extent = [lo.x, lo.y, hi.x, hi.y]
                .iter()
                .fold(extent, |m, v| m.max(v.abs()));
            pieces.push(piece);
        }
        areas.push(loop_area(&pieces));
        sealed.push(Sealed::new(&pieces));
    }
    let eps = 1e-12 * (1.0 + extent);
    let within = crossing::search(
        &sealed,
        &vec![false; sealed.len()],
        Search::Within,
        tol,
        eps,
        &mut budget,
    )?;
    let refusal = |i: usize| match (within.get(i), areas.get(i)) {
        (Some(&Some((_, at))), _) => Some(CombinedNestError::SelfCrossing { at }),
        (_, Some(&area)) if area <= tol * tol => Some(CombinedNestError::ZeroArea),
        _ => None,
    };
    let refused: Vec<bool> = (0..sealed.len()).map(|i| refusal(i).is_some()).collect();
    let between = crossing::search(&sealed, &refused, Search::Between, tol, eps, &mut budget)?;
    let containers = nesting::containers(&sealed, &refused, &mut budget)?;
    let ambiguous = |i: usize| match between.get(i) {
        Some(&Some((other, at))) => Some(CombinedNestError::Ambiguous { other, at }),
        _ => None,
    };
    let mut out = Vec::with_capacity(sealed.len());
    for i in 0..sealed.len() {
        if let Some(err) = refusal(i) {
            out.push(Err(err));
            continue;
        }
        let around = containers.get(i).map_or(&[][..], Vec::as_slice);
        let depth_of = |j: usize| containers.get(j).map_or(0, Vec::len);
        let verdict = match ambiguous(i).or_else(|| around.iter().find_map(|&j| ambiguous(j))) {
            Some(err) => Err(err),
            None => Ok(CombinedNesting {
                role: if around.len().is_multiple_of(2) {
                    LoopRole::Outer
                } else {
                    LoopRole::Hole
                },
                depth: around.len(),
                parent: around.iter().copied().max_by_key(|&j| depth_of(j)),
            }),
        };
        out.push(verdict);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Entity2D> {
        let p = |x, y| Point2::new(x, y);
        vec![
            Entity2D::Line { start: p(x0, y0), end: p(x1, y0) },
            Entity2D::Line { start: p(x1, y0), end: p(x1, y1) },
            Entity2D::Line { start: p(x1, y1), end: p(x0, y1) },
            Entity2D::Line { start: p(x0, y1), end: p(x0, y0) },
        ]
    }

    fn circle(cx: f64, cy: f64, radius: f64) -> Vec<Entity2D> {
        vec![Entity2D::Circle { center: Point2::new(cx, cy), radius }]
    }

    #[test]
    fn nested_side_by_side_crossing_and_duplicate_loops() {
        let nested = nest_loops(&[rect(10.0, 10.0, 90.0, 90.0), circle(50.0, 50.0, 10.0)], 0.01)
            .expect("ok");
        assert_eq!(nested[0], Ok(CombinedNesting { role: LoopRole::Outer, depth: 0, parent: None }));
        assert_eq!(nested[1], Ok(CombinedNesting { role: LoopRole::Hole, depth: 1, parent: Some(0) }));

        let apart = nest_loops(&[rect(10.0, 10.0, 50.0, 50.0), circle(100.0, 30.0, 10.0)], 0.01)
            .expect("ok");
        assert_eq!(apart[0].as_ref().map(|n| n.role), Ok(LoopRole::Outer));
        assert_eq!(apart[1].as_ref().map(|n| n.role), Ok(LoopRole::Outer));

        let cross = nest_loops(&[rect(10.0, 10.0, 90.0, 90.0), circle(90.0, 50.0, 10.0)], 0.01)
            .expect("ok");
        assert!(matches!(cross[0], Err(CombinedNestError::Ambiguous { other: 1, .. })));
        assert!(matches!(cross[1], Err(CombinedNestError::Ambiguous { other: 0, .. })));

        let dup = nest_loops(&[rect(10.0, 10.0, 90.0, 90.0), rect(10.0, 10.0, 90.0, 90.0)], 0.01)
            .expect("ok");
        assert!(matches!(dup[0], Err(CombinedNestError::Ambiguous { other: 1, .. })));
        assert!(matches!(dup[1], Err(CombinedNestError::Ambiguous { other: 0, .. })));
    }
}
