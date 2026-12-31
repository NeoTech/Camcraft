//! Issue #9398: the cuts of the setups after an angled turn, in the exact record of a
//! stock from a model.
//!
//! A turn that is no quarter turn drops the record of the cuts, so `unseen` asks the
//! body before that turn. What a later setup cut was not in it: a boss that Setup2 took
//! away still counted as stock in Setup3, and a clear low rapid was refused.
//!
//! The turn is rigid. So a later cut is turned back into the frame of the record and
//! made there, on the same closed mesh. That holds where the tool stands upright in that
//! frame: always, when the turns are about Z. A cut that leans there, or that comes from
//! below, is left out. So is an operation with a leaning or a rotary move, with all that
//! come after it in its setup (a pose can hold for the moves after it), and an arc out of
//! XY. What only such a cut took off still counts as stock, which is the safe side.
//!
//! The cuts of the setup that asks are not made: the box is the stock that comes in.
//!
//! Provenance: our own design notes (an upper bound of the metal stays one when true
//! cuts are taken off it, or left out); no vendor material consulted.

use super::super::super::{Ahead, Chain, Segment};
use super::unapply;
use crate::cl::{Move, is_vertical};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::CarryTurn;

/// How far the tool axis can be off +Z in the frame of the record (mm for each mm).
const UPRIGHT: f64 = 1e-9;
/// How much the turn can change the sweep of an arc (radians).
const SWEEP: f64 = 1e-6;

/// The place in the chain of its first turn that drops the record.
pub(super) fn first_tilt(chain: &Chain) -> Option<usize> {
    chain.segments.iter().position(|s| matches!(s.turn, Some(CarryTurn::Tilted(_))))
}

/// The point of the frame before `turns` that they take to `p`.
fn back(turns: &[CarryTurn], p: Point3) -> Point3 {
    turns.iter().rev().fold(p, |p, t| unapply(t, p))
}

/// Does a tool that is upright after `turns` stand upright before them too?
fn is_upright(turns: &[CarryTurn]) -> bool {
    let (tip, up) = (back(turns, Point3::new(0.0, 0.0, 0.0)), back(turns, Point3::new(0.0, 0.0, 1.0)));
    (up.x - tip.x).abs() <= UPRIGHT && (up.y - tip.y).abs() <= UPRIGHT && up.z > tip.z
}

/// `m` as it cut, in the frame before `turns`, which keep the tool upright. `None` for an
/// arc that this read does not know there.
fn turned_back(m: &Move, turns: &[CarryTurn]) -> Option<Move> {
    let mut out = Move { from: back(turns, m.from), to: back(turns, m.to), axis: None, ..*m };
    if let Some(arc) = &mut out.arc {
        if !arc.plane.is_xy() {
            return None;
        }
        // A turn about Z keeps the way round.
        let c = back(turns, Point3::new(arc.center.x, arc.center.y, 0.0));
        arc.center = Point2::new(c.x, c.y);
        // The noise of the turn can make a full circle of an arc whose ends are at one point.
        let (was, is) = (m.arc?.radius_sweep(m.from, m.to).1, arc.radius_sweep(out.from, out.to).1);
        if (was - is).abs() > SWEEP {
            return None;
        }
    }
    Some(out)
}

/// The later setups whose cuts come into the record, each with the turns from the
/// record to it. `n`: [`first_tilt`]. The last setup asks, and it is not one of them.
fn later(chain: &Chain, n: usize) -> impl Iterator<Item = (&Segment, Vec<CarryTurn>)> {
    let to = move |i: usize| chain.segments.iter().take(i + 1).skip(n).filter_map(|s| s.turn).collect::<Vec<_>>();
    let end = chain.segments.len().saturating_sub(1);
    chain.segments.iter().enumerate().take(end).skip(n).map(move |(i, s)| (s, to(i))).filter(|(_, turns)| is_upright(turns))
}

/// Does a cut of a later setup come into the record of this chain?
pub(in crate::rest) fn any(chain: &Chain) -> bool {
    first_tilt(chain).is_some_and(|n| later(chain, n).any(|(s, _)| s.ops.iter().any(|a| a.cut)))
}

/// The chain up to its first angled turn `n`; with `cuts_too`, the cuts of the later setups made there.
pub(super) fn up_to(chain: &Chain, n: usize, cuts_too: bool) -> Chain {
    let mut segments: Vec<Segment> = chain.segments.iter().take(n).cloned().collect();
    if !cuts_too {
        return Chain { segments };
    }
    let upright = |a: &&Ahead| a.moves.iter().all(|m| m.rotary.is_none() && m.axis.is_none_or(|a| is_vertical(&a)));
    let cuts = later(chain, n).flat_map(|(s, turns)| {
        let turn = |a: &Ahead| Ahead { moves: a.moves.iter().filter_map(|m| turned_back(m, &turns)).collect(), ..a.clone() };
        // A pose at the end of one operation can hold for the next one, which need not state it.
        s.ops.iter().take_while(upright).filter(|a| a.cut).map(turn).collect::<Vec<_>>()
    });
    if let Some(record) = segments.last_mut() {
        record.ops.extend(cuts);
    }
    Chain { segments }
}

#[cfg(test)]
#[path = "later_cuts_tests.rs"]
mod tests;
