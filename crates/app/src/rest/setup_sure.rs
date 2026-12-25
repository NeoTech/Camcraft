//! #7236: the sure grid of the operations ahead in a carried setup - a box that holds the uncut stock, carried through the setup turns, then cut by the sure law of `sure.rs`; our own design notes (an upper bound of the material stays an upper bound when cuts are left out), no vendor material consulted.
//!
//! [`PriorPlan::simulate_sure`] refuses a carried stock: its carried columns
//! are sampled at the cell centres, so a rib between two centres is not in
//! them (review of #7435), and they are no proof of air. This grid does not
//! read those columns. It starts each column at the top of a box that holds
//! the whole uncut stock, read from the stock's own shape and carried through
//! the turns ([`carried_top`]), and it lowers a column only where one move of
//! an operation ahead surely cut the whole cell.
//!
//! #9059 (F1): the cuts of the earlier setups count too, as moves and not as
//! sampled columns. Turns that keep the tool axis on +Z together map an
//! upright cut to an upright cut, so the sure law holds for the turned moves
//! on the last setup's lattice ([`carried_cuts`]). The cuts of a setup that
//! was since turned over, stood on its side or leaned are left out.
//!
//! The grid keeps more stock than there is, never less. No bound, no cut
//! ahead that counts: no grid, and the caller keeps its warning.

use super::{Ahead, Held, PriorPlan, atoms, nose_tips, stock_state};
use crate::cl::Move;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{self, CarryTurn, Dexel, SimOp};

/// How far the turned tool axis may sit from +Z and still be upright: the
/// carry's own limit for a rotation entry.
const UPRIGHT_EPS: f64 = 1e-9;

impl PriorPlan {
    /// The grid the operations ahead surely cut over a box that holds the
    /// uncut stock: those of the consumer's setup, and those of the earlier
    /// setups that still stand upright. A plan that crosses no setup gives
    /// its sure grid ([`Self::simulate_sure`]). A carry that cannot be read,
    /// no bound of the stock, no cut ahead that counts, or a cut of the
    /// consumer's setup that the sure law refuses, is an error: the caller
    /// reads it as unknown, the raw stock.
    pub fn simulate_setup_sure(&self) -> Result<Dexel, String> {
        let Some((_, own)) = self.carried.last() else {
            return self.simulate_sure();
        };
        let earlier = self.earlier_cuts();
        if own.is_empty() && earlier.is_empty() {
            return Err("no operation ahead cuts along this setup's tool axis".into());
        }
        let top = self.entry_top.ok_or("no bound of the uncut stock after the setup turns")?;
        let held = match &self.source {
            stock_state::Source::Batch(held) => held.as_ref().clone(),
            stock_state::Source::Chain(_) => return Err("a carried plan has no column chain".into()),
        };
        let mut dex = box_on_lattice(held, self.carried.iter().map(|(t, _)| t), top)?;
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        let tips = nose_tips(own);
        let ops: Vec<SimOp> = atoms(own, &tips).iter().map(|(op, _)| *op).collect();
        stock_sim::simulate_sure(&mut dex, &ops).map_err(|e| e.to_string())?;
        for (op, moves) in &earlier {
            camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
            // The law refuses before it lowers a column. A cut left out only
            // keeps stock, so the other cuts still count.
            if let Err(e) = stock_sim::simulate_sure(&mut dex, &[SimOp { moves, ..*op }]) {
                tracing::debug!("a cut of an earlier setup is no proof of air, its stock stands: {e}");
            }
        }
        Ok(dex)
    }

    /// The operations of the setups before the consumer's, each with its moves
    /// in the consumer's frame ([`carried_cuts`]).
    fn earlier_cuts(&self) -> Vec<(SimOp<'_>, Vec<Move>)> {
        let turns: Vec<&CarryTurn> = self.carried.iter().map(|(t, _)| t).collect();
        let before = std::iter::once(&self.ahead).chain(self.carried.iter().map(|(_, ops)| ops));
        // Segment `i` is cut before turn `i`; the last one is the consumer's.
        before.zip(0..turns.len()).flat_map(|(ops, i)| carried_cuts(ops, &turns[i..])).collect()
    }
}

/// The operations `ops` with their moves carried through `turns`; none when
/// the turns together do not keep the tool axis on +Z. A turning insert (its
/// nose path is no upright cut of its own) and an operation with a posed
/// move are left out.
fn carried_cuts<'a>(ops: &'a [Ahead], turns: &[&CarryTurn]) -> Vec<(SimOp<'a>, Vec<Move>)> {
    if !upright(turns) {
        return Vec::new();
    }
    ops.iter()
        .filter(|a| a.nose.is_none() && stock_sim::first_posed(&a.moves).is_none())
        .map(|a| {
            let op = SimOp { moves: &a.moves, radius: a.radius, ball: a.ball, cone: a.cone, corner: a.corner };
            (op, a.moves.iter().map(|m| carried_move(m, turns)).collect())
        })
        .collect()
}

fn through(p: Point3, turns: &[&CarryTurn]) -> Point3 {
    turns.iter().fold(p, |p, t| t.apply(p))
}

/// Do `turns` together keep the tool axis on +Z?
fn upright(turns: &[&CarryTurn]) -> bool {
    let (foot, tip) = (through(Point3::ZERO, turns), through(Point3::new(0.0, 0.0, 1.0), turns));
    (tip.x - foot.x).abs() <= UPRIGHT_EPS && (tip.y - foot.y).abs() <= UPRIGHT_EPS && (tip.z - foot.z - 1.0).abs() <= UPRIGHT_EPS
}

/// `m` carried through `turns`, which keep the tool axis on +Z. A rotation
/// about Z keeps the direction of an XY arc. An arc in a vertical plane does
/// not stay in its plane, but the sure law cuts nothing with one.
fn carried_move(m: &Move, turns: &[&CarryTurn]) -> Move {
    let mut out = *m;
    (out.from, out.to) = (through(m.from, turns), through(m.to, turns));
    if let Some(arc) = &mut out.arc
        && arc.plane.is_xy()
    {
        let c = through(Point3::new(arc.center.x, arc.center.y, m.from.z), turns);
        arc.center = Point2::new(c.x, c.y);
    }
    out
}

/// The lattice `held` stands on after `turns`, each column at `top`: the
/// carried columns give only the lattice, never a height.
pub(super) fn box_on_lattice<'a>(mut held: Held, turns: impl Iterator<Item = &'a CarryTurn>, top: f64) -> Result<Dexel, String> {
    for turn in turns {
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        held = match held {
            Held::Carried(c) => Held::Carried(c.carry_through(turn)?),
            Held::Plain(_) => return Err("a plain prior stock cannot be carried between setups".into()),
        };
    }
    let mut dex = held.into_tops()?;
    dex.stock_z = top;
    for k in 0..dex.nx * dex.ny {
        dex.set(k, top);
    }
    Ok(dex)
}

/// The top of `bound` (a box that holds the uncut stock, in the first
/// setup's frame) carried through `turns`: each turn maps the box's eight
/// corners, and the box of the images holds the turned stock. `None`
/// without a finite bound.
pub(super) fn carried_top<'a>(bound: Option<(Point3, Point3)>, turns: impl Iterator<Item = &'a CarryTurn>) -> Option<f64> {
    let (mut lo, mut hi) = bound?;
    // `min`/`max` drop a NaN: a corner that is not a number is no bound.
    let finite = |p: Point3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    if !(finite(lo) && finite(hi)) {
        return None;
    }
    for turn in turns {
        let (mut l, mut h) = (Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY), Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY));
        for i in 0..8 {
            let c = Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
            let p = turn.apply(c);
            l = Point3::new(l.x.min(p.x), l.y.min(p.y), l.z.min(p.z));
            h = Point3::new(h.x.max(p.x), h.y.max(p.y), h.z.max(p.z));
        }
        if !(finite(l) && finite(h)) {
            return None;
        }
        (lo, hi) = (l, h);
    }
    Some(hi.z)
}

#[cfg(test)]
#[path = "setup_sure_tests.rs"]
mod tests;
