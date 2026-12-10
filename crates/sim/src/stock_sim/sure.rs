//! Issue #6224: the "sure" cut of a program - each tool read as a flat disc shrunk by the cell's half diagonal and lifted to the height of its rim, so a column read at its cell centre bounds the whole cell from above; our own derivation (an erosion of the tool footprint on the dexel lattice); no vendor material consulted.
//!
//! The column grid keeps one height per cell, read at the cell centre:
//! a cutter lowers the whole column when its footprint covers the
//! centre. A ridge narrower than one cell can then stand between two
//! lowered centres, and a 90-degree corner turned to the grid can stand
//! inside a lowered cell. Such a grid is no proof of air (#5873, #6224).
//!
//! The sure cut fixes the direction of the error. Each point `p` of a
//! cell lies within `h = cell * sqrt(2) / 2` of its centre `q`. A tool
//! whose plan footprint has radius `r` and whose profile rises by
//! `f(d)` at distance `d` from the axis leaves at `p` no more than the
//! lowest `z(t) + f(|p - c(t)|)` along its path. For `|q - c| <= r - h`,
//! `|p - c| <= r` and `f(|p - c|) <= f(r)`. So a flat disc of radius
//! `r - h` riding `f(r)` above the tip, cut at the centre `q`, never
//! lowers the column under the stock at any point of its cell. The
//! column engine flattens arcs to chords within `cell / 4`
//! ([`super::simulate`]), so the disc shrinks by that much more.
//!
//! The sure grid can only keep more stock than the cut grid: it is for
//! a law that acquits on the grid's word, never for a rest pass.

use super::cut::SimOp;
use crate::cl::Move;

/// One operation's sure cut: its moves lifted to the tool's rim, and the
/// shrunk radius of its flat disc.
#[derive(Clone, Debug)]
pub struct SureOp {
    moves: Vec<Move>,
    radius: f64,
}

impl SureOp {
    /// The flat-disc operation the column engine cuts.
    #[must_use]
    pub fn op(&self) -> SimOp<'_> {
        SimOp { moves: &self.moves, radius: self.radius, ball: false, cone: None, corner: None }
    }
}

/// The height of the tool's profile at its rim, over the tip the moves
/// carry: 0 for a flat end or a drill's flute, the radius for a ball,
/// the corner for a bull nose, `radius * cot` for a cone read from its
/// virtual sharp. `None` when a number is not finite or negative.
fn rim_rise(op: &SimOp<'_>) -> Option<f64> {
    let rise = match (op.cone, op.corner) {
        (Some(cot), _) => op.radius * cot,
        (None, Some(c)) => c,
        (None, None) if op.ball => op.radius,
        (None, None) => 0.0,
    };
    (rise.is_finite() && rise >= 0.0).then_some(rise)
}

/// `op`'s sure cut on a lattice of `cell`: `None` when the tool is too
/// small to cover any whole cell (it cuts nothing sure), or when a
/// number of it is unknown (it is no proof of a cut either way, so it
/// cuts nothing). A move in a vertical-plane arc is dropped: its centre
/// would bend under the lift, and a cut left out only keeps stock.
#[must_use]
pub fn sure_op(op: &SimOp<'_>, cell: f64) -> Option<SureOp> {
    if !(cell.is_finite() && cell > 0.0 && op.radius.is_finite()) {
        return None;
    }
    let shrink = cell * std::f64::consts::FRAC_1_SQRT_2 + cell * 0.25;
    let radius = op.radius - shrink;
    let rise = rim_rise(op)?;
    if radius <= 0.0 {
        return None;
    }
    let moves = op
        .moves
        .iter()
        .filter(|m| m.arc.as_ref().is_none_or(|a| a.plane.is_xy()))
        .map(|m| {
            let mut m = *m;
            m.from.z += rise;
            m.to.z += rise;
            m
        })
        .collect();
    Some(SureOp { moves, radius })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::geometry::Point3;

    fn feed(x: f64) -> Move {
        Move {
            rotary: None,
            kind: MoveKind::Feed,
            from: Point3::new(x, -10.0, 5.0),
            to: Point3::new(x, 10.0, 5.0),
            feed: Some(100.0),
            arc: None,
            axis: None,
        }
    }

    fn op(moves: &[Move], ball: bool, cone: Option<f64>, corner: Option<f64>) -> SimOp<'_> {
        SimOp { moves, radius: 3.0, ball, cone, corner }
    }

    #[test]
    fn each_tool_shrinks_and_rides_its_rim() {
        let m = [feed(0.0)];
        let shrink = 0.5 * std::f64::consts::FRAC_1_SQRT_2 + 0.125;
        for (o, rise) in [
            (op(&m, false, None, None), 0.0),
            (op(&m, true, None, None), 3.0),
            (op(&m, false, None, Some(1.0)), 1.0),
            (op(&m, false, Some(2.0), None), 6.0),
        ] {
            let Some(s) = sure_op(&o, 0.5) else { panic!("{o:?} cuts nothing sure") };
            let s = s.op();
            assert!((s.radius - (3.0 - shrink)).abs() < 1e-12, "{o:?}");
            assert!(!s.ball && s.cone.is_none() && s.corner.is_none());
            assert!((s.moves[0].from.z - (5.0 + rise)).abs() < 1e-12, "{o:?}");
        }
    }

    #[test]
    fn a_tool_under_a_cell_or_an_unknown_number_cuts_nothing_sure() {
        let m = [feed(0.0)];
        let small = SimOp { radius: 0.3, ..op(&m, false, None, None) };
        assert!(sure_op(&small, 0.375).is_none());
        assert!(sure_op(&op(&m, false, None, None), f64::NAN).is_none());
        assert!(sure_op(&op(&m, false, Some(f64::INFINITY), None), 0.375).is_none());
        assert!(sure_op(&SimOp { radius: f64::NAN, ..op(&m, false, None, None) }, 0.375).is_none());
    }
}
