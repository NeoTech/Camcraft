//! The user's word that the fixtures of the other setups are off the machine while a setup runs
//! (#10170): one undo step, for the fixtures that `fixture_elsewhere` names now and no other. One that
//! cannot be read is not covered.
//!
//! Provenance: our own command over our own setup record.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::fixture_elsewhere::{self, Stands};
use crate::{model, posting, schema::SetupDef, setup};

/// Answer the question of one setup.
#[derive(Debug)]
pub struct ConfirmFixturesOff {
    setup: String,
    fixtures: Vec<Stands>,
    prev: Option<Vec<String>>,
    next: Option<Vec<String>>,
}

impl ConfirmFixturesOff {
    /// Yes: each fixture that the question names is off the machine.
    ///
    /// # Errors
    /// Refused by name: no such setup, a program that cannot be read yet, or no question of this
    /// setup that waits for an answer that a yes can give.
    pub fn yes(world: &World, name: &str) -> Result<Self, CommandError> {
        let prev = stored(world, name)?;
        posting::program_ops(world).map_err(CommandError::Invalid)?;
        let open = fixture_elsewhere::questions(world).into_iter().find(|q| q.setup.as_deref() == Some(name) && !q.answered);
        let q = open.ok_or_else(|| CommandError::Invalid(format!("'{name}' has no question about fixtures of other setups that waits for an answer")))?;
        let fixtures: Vec<Stands> = q.covered().cloned().collect();
        let next: Vec<String> = q.marks.iter().flatten().cloned().collect();
        let has = |m: &String| prev.as_ref().is_some_and(|p| p.contains(m));
        if next.iter().all(has) {
            return Err(CommandError::Invalid(q.text()));
        }
        Ok(Self { setup: name.to_owned(), fixtures, prev, next: Some(next) })
    }

    /// No: the yes that is stored for the setup goes.
    ///
    /// # Errors
    /// Refused by name: no such setup, or no yes that is stored.
    pub fn no(world: &World, name: &str) -> Result<Self, CommandError> {
        let prev = stored(world, name)?;
        if prev.is_none() {
            return Err(CommandError::Invalid(format!("'{name}' has no stored answer about fixtures of other setups")));
        }
        Ok(Self { setup: name.to_owned(), fixtures: Vec::new(), prev, next: None })
    }

    /// The fixtures that the yes covers.
    #[must_use]
    pub fn fixtures(&self) -> &[Stands] {
        &self.fixtures
    }

    fn write(&self, world: &World, word: &Option<Vec<String>>) {
        if let (Some(e), Some(def)) = (model::find_by_name(world, &self.setup), setup::def_of(world, &self.setup)) {
            e.entity_view(world).set(SetupDef { fixtures_off: word.clone(), ..def });
        }
    }
}

fn stored(world: &World, name: &str) -> Result<Option<Vec<String>>, CommandError> {
    setup::def_of(world, name).map(|d| d.fixtures_off).ok_or_else(|| CommandError::NotFound(name.to_owned()))
}

impl Command for ConfirmFixturesOff {
    fn apply(&self, world: &World) {
        self.write(world, &self.next);
    }

    fn invert(&self, world: &World) {
        self.write(world, &self.prev);
    }
}
