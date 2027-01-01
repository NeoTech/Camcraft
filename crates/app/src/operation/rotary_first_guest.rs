//! The first turns of a program against steel that is no fixture of the setup of the operation (#10170):
//! for the question about the fixtures of the other setups (`fixture_elsewhere`).
//!
//! Provenance: our own wiring of the law of `rotary_first_law`; no vendor material consulted.

use flecs_ecs::prelude::World;

use super::super::rotary_first_steel::Fixtures;
use super::{Turning, first_turn, turning, ways};
use crate::fixture::{FixtureBox, MeshedFixture};

/// The first turns of the program, whatever post writes it: for steel that is no fixture of the
/// setup of the operation (#10170).
pub(crate) struct FirstTurns(Vec<Turning>);

impl FirstTurns {
    pub(crate) fn read(world: &World) -> Self {
        // The turns that the mounted post writes, and those that another post can write.
        let mut all = turning(world, None);
        all.extend(turning(world, Some(&|_| None)));
        Self(all)
    }

    /// Does the first turn of the operation `name` go through this steel, or can nobody say so?
    pub(crate) fn meet(&self, world: &World, name: &str, steel: &FixtureBox, mesh: Option<&MeshedFixture>) -> bool {
        self.0.iter().filter(|t| t.name == name).any(|t| {
            let struck = || {
                let steel = Fixtures::of_steel(world, &t.op, &t.machine, steel, mesh)?;
                let job = super::super::collect_job(world, &t.op, &t.name).map_err(|e| e.to_string())?;
                let turn = first_turn(t, job.hs.clearance)?;
                steel.struck(&t.machine, &turn, &|turn| ways(&t.machine, turn)).map(|s| !s.names.is_empty())
            };
            let found: Result<bool, String> = struck();
            found.unwrap_or(true)
        })
    }
}
