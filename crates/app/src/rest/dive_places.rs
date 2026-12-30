//! The cuts of the program ahead as moves, for the proof that a rapid down is clear (#9581): the sure grid has one height for a
//! cell, and the place of a wall is only in the moves that cut it.
//! Provenance: our own design (`verify::DiveProof`).

use super::plate::Plate;
use super::stock_state::Source;
use super::ahead::Ahead;
use super::{PriorPlan, atoms, nose_tips};
use crate::cl::Move;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{CarryTurn, SimOp, upright_all_along};
use crate::verify::Place;

/// The cuts of `plan` alone, without its copies. `tips` are the nose tips of its operations.
fn cuts<'a>(plan: &'a PriorPlan, tips: Option<&'a Vec<Vec<Move>>>) -> Vec<SimOp<'a>> {
    match (&plan.source, tips) {
        (Source::Chain(chain), _) => chain.atoms().collect(),
        (Source::Batch(_), Some(tips)) => atoms(&plan.ahead, tips).into_iter().map(|(op, _)| op).collect(),
        (Source::Batch(_), None) => Vec::new(),
    }
}

/// How far the turned tool axis can be off +Z (mm for each mm): under the noise of a distance at each height of a machine.
const UPRIGHT: f64 = 1e-9;
/// How much the turn can change the sweep of an arc (radians).
const SWEEP: f64 = 1e-6;

/// `ahead` as it cut, in the frame that `turns` lead to (#8921). `None` where its tool does not stand upright there: a cut from
/// below or from the side does not open the stock from above. A move whose cut this read does not know is left out: one that
/// leans at its start or at its end too, also where it states an upright axis.
fn turned(ahead: &Ahead, turns: &[CarryTurn]) -> Option<Ahead> {
    let to = |p: Point3| turns.iter().fold(p, |p, t| t.apply(p));
    let (tip, up) = (to(Point3::new(0.0, 0.0, 0.0)), to(Point3::new(0.0, 0.0, 1.0)));
    let upright = (up.x - tip.x).abs() <= UPRIGHT && (up.y - tip.y).abs() <= UPRIGHT && up.z > tip.z;
    if !upright {
        return None;
    }
    let known = ahead.moves.iter().zip(upright_all_along(&ahead.moves)).filter(|(m, upright)| *upright && m.arc.is_none_or(|a| a.plane.is_xy()));
    let moves = known.filter_map(|(was, _)| {
        let mut m = *was;
        (m.from, m.to, m.axis) = (to(was.from), to(was.to), None);
        if let Some(arc) = &mut m.arc {
            // A turn about Z keeps the way round.
            let c = to(Point3::new(arc.center.x, arc.center.y, 0.0));
            arc.center = Point2::new(c.x, c.y);
            // The noise of the turn can make a full circle of an arc whose ends are at one point.
            let (before, after) = (was.arc?.radius_sweep(was.from, was.to).1, arc.radius_sweep(m.from, m.to).1);
            if (before - after).abs() > SWEEP {
                return None;
            }
        }
        Some(m)
    });
    Some(Ahead { moves: moves.collect(), ..ahead.clone() })
}

impl PriorPlan {
    /// #8921: `read` with what was cut before the path in a setup that takes its stock from an earlier one. The cuts of the
    /// setup count where they are. Those of the setups before count as they come through the turns, but not where the setup
    /// declares a block over or past the stock that it takes (#9073, #9139): no earlier cut went through that block.
    /// `None` for a plan with no turn, and for one of a pattern folder: each copy sees other cuts.
    pub(crate) fn at_the_carried_place<T>(&self, read: impl FnOnce(&[Place<'_>]) -> T) -> Option<T> {
        let (_, own) = self.carried.last().filter(|_| self.copies.is_empty() && !self.in_folder)?;
        let mut before: Vec<Ahead> = Vec::new();
        if self.over.is_none() && self.past.is_none() {
            let turns: Vec<CarryTurn> = self.carried.iter().map(|(turn, _)| *turn).collect();
            let setups = std::iter::once(&self.ahead).chain(self.carried.iter().map(|(_, ops)| ops)).take(turns.len());
            before.extend(setups.enumerate().flat_map(|(i, ops)| ops.iter().filter_map(|a| turned(a, turns.get(i..)?)).collect::<Vec<_>>()));
        }
        let tips = [nose_tips(&before), nose_tips(own)];
        let cuts = [&before[..], &own[..]].into_iter().zip(&tips).flat_map(|(ops, tips)| atoms(ops, tips)).map(|(op, _)| op).collect();
        Some(read(&[Place { cuts, parts: Vec::new(), top: None }]))
    }

    /// `read` with what was cut at each place of the path: what cuts all of them, and the rest as each copy of a pattern folder
    /// sees it. The moves are those that [`PriorPlan::simulate_sure`] cuts, also when its grid came from the cache.
    pub(crate) fn at_each_place<T>(&self, read: impl FnOnce(&[Place<'_>]) -> T) -> T {
        let tips: Vec<Vec<Vec<Move>>> = std::iter::once(self).chain(&self.copies).map(|p| nose_tips(&p.ahead)).collect();
        let all = cuts(self, tips.first());
        if self.copies.is_empty() {
            return read(&[Place { cuts: all, parts: Vec::new(), top: self.top }]);
        }
        let places: Vec<Place<'_>> = self.copies.iter().enumerate().map(|(k, copy)| Place {
            cuts: all.iter().copied().chain(cuts(copy, tips.get(k + 1))).collect(),
            parts: copy.plate.as_ref().map_or_else(Vec::new, |p| Plate::parts(p).to_vec()),
            top: copy.top,
        }).collect();
        read(&places)
    }
}

#[cfg(test)]
#[path = "dive_places_tests.rs"]
mod tests;
