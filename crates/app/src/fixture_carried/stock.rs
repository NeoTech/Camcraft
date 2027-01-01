//! The stock that a setup takes over, as the gate reads its fixtures against it (#10010).
//!
//! The rest chain stops at a clip and reads the uncut block there. The program simulation can bring in another
//! body: with cuts of a setup before, or with metal beside that block ([`Program::way`]).
//!
//! - **The chain is asked first, and its hold stands.**
//! - **Where the chain is clear, the real body is asked too, each time.** No box answers in its place: the gate holds
//!   steel some cells away from a body too (#8503), and a box does not say what the simulation refuses.
//! - **A real body that cannot be read holds the post** by name. It is never left out.
//!
//! Provenance: our own design.

use std::cell::OnceCell;
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use super::FIXTURE_HOLD_NOT_JUDGED;
use crate::geometry::Triangle;
use crate::held_stock::{Program, Way, fits};
use crate::setup_stock;
use crate::stock_sim::Body;

pub(super) struct Stock<'a> {
    program: &'a Program<'a>,
    setup: String,
    chain: Option<(String, Arc<Body>)>,
    /// Why the carry chain could not be read, if any (#10286).
    chain_err: Option<String>,
    /// The setup before: it leaves the real body.
    from: String,
    way: OnceCell<Way>,
    real: OnceCell<Result<Option<Arc<Body>>, String>>,
    uncut: OnceCell<Option<Vec<Triangle>>>,
}

impl<'a> Stock<'a> {
    /// The stock that comes into `setup` before its operation `name`; preserves
    /// a carry error so fixtures standing inside a refused stock still hold.
    pub(super) fn of(program: &'a Program<'a>, name: &str, setup: Option<&str>, tool_r: f64) -> Option<Self> {
        // Other carry refusals are surfaced by the setup's own operations (#318/#319);
        // only OBLIQUE_STOCK lets ops like Face/Drill generate and still needs fixture checks (#10286).
        let (chain, chain_err) = match crate::rest::entered_body(program.world, name, setup, tool_r) {
            Ok(chain) => (chain, None),
            Err(why) if why == crate::stock_follow::OBLIQUE_STOCK => (None, Some(why)),
            Err(_) => return None,
        };
        // With no declared setup there is one hold: no chain crosses, and no stock is taken over.
        let setup = setup.unwrap_or_default().to_owned();
        let from = setup_stock::previous(program.world, &setup).unwrap_or_default();
        Some(Self {
            program,
            setup,
            chain,
            chain_err,
            from,
            way: OnceCell::new(),
            real: OnceCell::new(),
            uncut: OnceCell::new(),
        })
    }

    fn way(&self) -> &Way {
        self.way.get_or_init(|| if self.setup.is_empty() { Way::InTheChain } else { self.program.way(&self.setup, self.chain.as_ref().map(|c| c.0.as_str())) })
    }

    /// The real body, where the chain does not have it.
    fn real(&self) -> Result<Option<&Body>, &str> {
        match self.way() {
            Way::Real(start) => self.real.get_or_init(|| self.program.body(&self.setup, start)).as_ref().map(|b| b.as_deref()).map_err(String::as_str),
            Way::Unknown(why) => Err(why),
            Way::InTheChain => Ok(None),
        }
    }

    /// What `judge` says of `fixture`, the body that it read, and the setup that leaves it.
    /// `clear`: no steel stands in it. `None`: the setup takes no cut stock over.
    ///
    /// # Errors
    /// The real body cannot be read: the line for `fixture`.
    fn origin(&self) -> Option<String> {
        setup_stock::walk_carried_origin(self.program.world, Some(&self.setup), false)
            .map(|(o, _)| o)
            .or_else(|| (!self.from.is_empty()).then(|| self.from.clone()))
    }

    fn uncut_tris(&self) -> Option<&[Triangle]> {
        self.uncut
            .get_or_init(|| {
                let world = self.program.world;
                let origin = self.origin()?;
                let sname = crate::setup::stock_entity_name(world, Some(&origin));
                let se = crate::model::find_by_name(world, &sname)?;
                let raw = crate::model::world_facets(world, &se)?;
                let rel = crate::setup_relative::transform_between(world, &origin, &self.setup).ok()?;
                Some(raw.iter().map(|t| crate::fixture_clash::place(*t, rel)).collect())
            })
            .as_deref()
    }

    fn clear_of_uncut(&self, fe: &Entity) -> bool {
        let Some(tris) = self.uncut_tris() else { return false };
        let Some(steel) = crate::model::world_facets(self.program.world, fe) else { return false };
        !crate::fixture_clash::meet(
            &crate::fixture_clash::Solid::new(tris),
            &crate::fixture_clash::Solid::new(&steel),
        )
    }

    fn hold_line(&self, fixture: &str, why: &str) -> String {
        let way = if why == crate::stock_follow::OBLIQUE_STOCK {
            let block = self.origin().unwrap_or_else(|| self.from.clone());
            format!("set the stock of '{block}' square to the axes (turning the part if needed) and keep '{fixture}' clear")
        } else {
            format!("give '{}' its own stock", self.setup)
        };
        format!(
            "setup '{}': fixture '{fixture}' {FIXTURE_HOLD_NOT_JUDGED} setup '{}': {why} - the post is held; {way}",
            self.setup, self.from
        )
    }

    pub(super) fn read<T>(
        &self, fixture: &str, fe: &Entity, mut judge: impl FnMut(&Body) -> T, clear: impl Fn(&T) -> bool,
    ) -> Option<Result<(T, &Body, &str), String>> {
        if let Some(why) = self.chain_err.as_deref() {
            if why == crate::stock_follow::OBLIQUE_STOCK && self.clear_of_uncut(fe) {
                return None;
            }
            return Some(Err(self.hold_line(fixture, why)));
        }
        let said = self.chain.as_ref().map(|(origin, body)| (judge(body), &**body, origin.as_str()));
        if said.as_ref().is_some_and(|s| !clear(&s.0)) {
            return said.map(Ok);
        }
        match self.real() {
            Ok(None) => said.map(Ok),
            Ok(Some(body)) => Some(Ok((judge(body), body, self.from.as_str()))),
            Err(why) => Some(Err(self.hold_line(fixture, why))),
        }
    }

    /// The way out of a hold by the chain, `body`, where the real body is clear: the setup of that block takes the
    /// part over, and the chain goes through it. Empty where there is none.
    pub(super) fn way_out(&self, body: &Body, clear: impl FnOnce(&Body) -> bool) -> String {
        let way = || {
            let world = self.program.world;
            let (origin, _) = self.chain.as_ref().filter(|c| std::ptr::eq(&*c.1, body))?;
            let before = setup_stock::previous(world, origin)?;
            let real = self.real().ok().flatten()?;
            if setup_stock::carry_refusal(world, origin).is_some() || !clear(real) {
                return None;
            }
            // A setup that takes a stock over and states a larger one is held too (#9239).
            let larger = setup_stock::has_declared_stock(world, Some(origin)) && !fits(world, origin, &before).unwrap_or(false);
            let first = if larger { format!("set the stock of '{origin}' to the one of '{before}', and ") } else { String::new() };
            Some(format!("; if '{origin}' holds the part of '{before}', {first}let '{origin}' take what '{before}' leaves behind"))
        };
        way().unwrap_or_default()
    }
}

/// Is `clear` true of the stock that comes into `setup`, as far as it can be read? Where somebody picked a block on
/// the way, the simulation can have another body than the check (#9854). Then it is asked of both. An operation before that
/// block with no path yet has no body: the post names it, and the answer is asked again with its path.
pub(super) fn is_clear(world: &World, setup: &str, clear: impl Fn(&Body) -> bool) -> bool {
    let program = Program::by_the_tools(world);
    let Way::Real(start) = program.way(setup, None) else { return false };
    program.body(setup, &start).ok().flatten().is_some_and(|b| clear(&b))
        && (!start.picked || program.incoming(setup).is_ok_and(|b| b.is_none_or(|b| clear(&b))))
}
