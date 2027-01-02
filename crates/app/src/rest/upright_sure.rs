//! #9395, #10114: the sure grid of the upright operations ahead, where the program ahead has no other - beside a leaning operation, which the column engine refuses, and over a stock that comes from an earlier setup; our own design notes (an upper bound of the material stays an upper bound when cuts are left out, and a rigid turn keeps a cut), no vendor material consulted.
//!
//! [`PriorPlan::simulate_sure`] refuses the whole list at the first cut that
//! leans, so a Face ahead of two leaning operations was lost to the second one.
//! This grid leaves each operation with a leaning cut out whole and keeps the
//! others. It keeps more stock than there is, never less. What only a leaning
//! operation cut still stands in it.
//!
//! A carried stock has no sure grid either: its columns are sampled at the cell
//! centres. So [`PriorPlan::carried_upright_sure`] does not read them. It starts
//! each column at the top of a box that holds the whole uncut stock, as
//! `setup_sure` does, and cuts it with the MOVES of the operations ahead: those of
//! the setup, and those of each setup before, turned as the part is turned. Only
//! an operation whose tool stands upright in this setup counts. A cut from below
//! or from the side does not open the stock from above, and it is left out.

use super::across::Chain;
use super::ahead::Ahead;
use super::copies::V;
use super::declared_over::DeclaredOver;
use super::declared_past::{can_leave_gaps, is_wider};
use super::{PriorPlan, atoms, nose_tips, setup_sure, stock_state};
use crate::cl::{Move, is_vertical};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::schema::Toolpath;
use crate::stock_sim::{self, CarryTurn, Dexel, SimOp, first_posed};

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

/// How far the turned tool axis can be off +Z (mm for each mm): under the noise
/// of a distance at each height of a machine.
const UPRIGHT: f64 = 1e-9;
/// How much the turn can change the sweep of an arc (radians).
const SWEEP: f64 = 1e-6;

/// The upright operations of `ahead` as their own stock chain, on the lattice
/// of the whole list (`min_r`). `None` when none of them leans, when all do, or
/// when the chain cannot model the stock: the caller has then no such grid.
pub(super) fn stage(world: &World, setup: Option<&str>, min_r: f64, ahead: &[&Ahead]) -> Result<Option<Box<stock_state::Plan>>, String> {
    let leans = |a: &Ahead| {
        let path = crate::model::find_by_name(world, &a.name);
        path.and_then(|e| e.entity_view(world).try_get::<&Toolpath>(|p| first_posed(&p.path.moves).is_some())).unwrap_or(true)
    };
    let upright: Vec<&Ahead> = ahead.iter().copied().filter(|a| !leans(a)).collect();
    if upright.is_empty() || upright.len() == ahead.len() {
        return Ok(None);
    }
    Ok(stock_state::stage(world, setup, min_r, &upright)?.map(Box::new))
}

/// Is the uncut stock that comes in all the metal that a path of `setup` can meet? Not
/// at a copy of a pattern folder (`at`), and not where the setup declares a block over
/// that stock (#9073), in its gaps (#9139) or past a side of it: no earlier setup cut
/// that block. A stock that cannot be read is a no. A block that a setup between
/// declares holds the post by its own law (#9140).
pub(super) fn one_block(world: &World, chain: &Chain, setup: Option<&str>, at: &[V]) -> bool {
    let over = || DeclaredOver::of(world, chain, setup, at);
    at.is_empty() && matches!(over(), Ok(None)) && !can_leave_gaps(world, chain, setup) && !is_wider(world, chain, setup)
}

/// `ahead` as it cut, in the frame that `turns` lead to. `None` where its tool
/// does not stand upright there, and for an operation with a leaning or a rotary
/// move: a pose holds for the moves after it, so no move of it counts.
fn turned(ahead: &Ahead, turns: &[CarryTurn]) -> Option<Ahead> {
    let to = |p: Point3| turns.iter().fold(p, |p, t| t.apply(p));
    let (tip, up) = (to(Point3::new(0.0, 0.0, 0.0)), to(Point3::new(0.0, 0.0, 1.0)));
    let upright = (up.x - tip.x).abs() <= UPRIGHT && (up.y - tip.y).abs() <= UPRIGHT && up.z > tip.z;
    if !upright || ahead.moves.iter().any(|m| m.rotary.is_some() || m.axis.is_some_and(|a| !is_vertical(&a))) {
        return None;
    }
    let turn = |was: &Move| {
        let mut m = Move { from: to(was.from), to: to(was.to), axis: None, ..*was };
        if let Some(arc) = m.arc.as_mut().filter(|a| a.plane.is_xy()) {
            // A turn about Z keeps the way round.
            let c = to(Point3::new(arc.center.x, arc.center.y, 0.0));
            arc.center = Point2::new(c.x, c.y);
            // The noise of the turn can make a full circle of an arc whose ends are almost at one point.
            let (before, after) = (was.arc?.radius_sweep(was.from, was.to).1, arc.radius_sweep(m.from, m.to).1);
            if (before - after).abs() > SWEEP {
                return None;
            }
        }
        Some(m)
    };
    Some(Ahead { moves: ahead.moves.iter().filter_map(turn).collect(), ..ahead.clone() })
}

impl PriorPlan {
    /// Can [`Self::simulate_upright_sure`] have a grid? It has none by design for a plan
    /// of one setup with no leaning operation, and where [`one_block`] is a no.
    pub fn has_upright_sure(&self) -> bool {
        if self.carried.is_empty() { self.upright.is_some() } else { self.one_block }
    }

    /// The grid that the upright operations ahead surely cut, where
    /// [`Self::simulate_sure`] has none: beside a leaning operation of the setup,
    /// and over a carried stock ([`Self::carried_upright_sure`]). An error when no
    /// such grid can be read, and for a plan that needs none. The caller reads the
    /// raw stock.
    pub fn simulate_upright_sure(&self) -> Result<Dexel, String> {
        if !self.carried.is_empty() {
            return self.carried_upright_sure();
        }
        self.upright.as_ref().ok_or("no sure grid of the upright operations ahead")?.simulate(stock_state::Kind::Sure, true)
    }

    /// #10114: a box that holds the uncut carried stock, less what the upright
    /// operations ahead cut, in this setup and in the setups before.
    ///
    /// # Errors
    /// No such cut, no bound of the stock, a turn that the lattice cannot hold, and
    /// metal that no earlier setup had ([`one_block`]).
    fn carried_upright_sure(&self) -> Result<Dexel, String> {
        if !self.one_block {
            return Err("a copy of a pattern folder, or the block that the setup declares, can have metal that no earlier setup cut".into());
        }
        let turns: Vec<CarryTurn> = self.carried.iter().map(|(turn, _)| *turn).collect();
        let setups = std::iter::once(&self.ahead).chain(self.carried.iter().map(|(_, ops)| ops));
        // The turns after a setup lead from it to this one; there is none after the last.
        let ahead: Vec<Ahead> = setups.enumerate().flat_map(|(i, ops)| ops.iter().map(move |a| (i, a))).filter_map(|(i, a)| turned(a, turns.get(i..)?)).collect();
        if ahead.is_empty() {
            return Err("no upright operation ahead cuts the carried stock".into());
        }
        let top = self.entry_top.ok_or("no bound of the uncut stock after the setup turns")?;
        let held = match &self.source {
            stock_state::Source::Batch(held) => held.as_ref().clone(),
            stock_state::Source::Chain(_) => return Err("a carried plan has no column chain".into()),
        };
        let mut dex = setup_sure::box_on_lattice(held, turns.iter(), top)?;
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        let tips = nose_tips(&ahead);
        let ops: Vec<SimOp> = atoms(&ahead, &tips).iter().map(|(op, _)| *op).collect();
        stock_sim::simulate_sure(&mut dex, &ops).map_err(|e| e.to_string())?;
        Ok(dex)
    }
}

#[cfg(test)]
#[path = "upright_sure_tests.rs"]
mod tests;
