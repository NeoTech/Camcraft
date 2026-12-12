//! `SetSetupPallet` (#5556): state which pallet a setup sits on (e.g.
//! `"1"` or `"A"`), change it, or clear it (`None`). Trims whitespace
//! and normalizes empty strings to `None`.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::SetupDef;

/// Write a setup's pallet name; `None` states none.
#[derive(Debug)]
pub struct SetSetupPallet {
    setup: String,
    prev: Option<String>,
    next: Option<String>,
}

impl SetSetupPallet {
    pub fn new(world: &World, setup: &str, next: Option<&str>) -> Result<Self, CommandError> {
        let next = next.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        let entity = model::find_by_name(world, setup)
            .ok_or_else(|| CommandError::NotFound(setup.to_string()))?;
        let prev = entity
            .entity_view(world)
            .try_get::<&SetupDef>(|d| d.pallet.clone())
            .ok_or_else(|| CommandError::Invalid(format!("'{setup}' is not a setup")))?;
        if prev == next {
            return Err(CommandError::Invalid(match &next {
                None => format!("setup '{setup}' states no pallet"),
                Some(p) => format!("setup '{setup}' already sits on pallet '{p}'"),
            }));
        }
        Ok(Self { setup: setup.to_owned(), prev, next })
    }

    #[must_use]
    pub fn setup(&self) -> &str {
        &self.setup
    }
}

fn write(world: &World, setup: &str, value: Option<String>) {
    let Some(entity) = model::find_by_name(world, setup) else {
        return;
    };
    let view = entity.entity_view(world);
    if let Some(mut def) = view.try_get::<&SetupDef>(|d| d.clone()) {
        def.pallet = value;
        view.set(def);
    }
}

impl Command for SetSetupPallet {
    fn apply(&self, world: &World) {
        write(world, &self.setup, self.next.clone());
    }

    fn invert(&self, world: &World) {
        write(world, &self.setup, self.prev.clone());
    }
}
