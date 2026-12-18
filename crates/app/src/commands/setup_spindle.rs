//! `SetSetupSpindle` (#4599 part b1): state the work spindle a setup runs on, change it, or
//! clear it (`None`, the machine's first work spindle). Construction validates the id against
//! the setup's machine, snapshots the previous value and refuses a no-op; `apply` / `invert` are
//! pure writes of `SetupDef::spindle`, so undo puts the previous spindle back exactly.
//!
//! Provenance: our own design (the `SetSetupWorkholdingRpm` shape, #1031).

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::SetupDef;

/// Write a setup's work spindle; `None` runs it on the first work spindle.
#[derive(Debug)]
pub struct SetSetupSpindle {
    setup: String,
    prev: Option<String>,
    next: Option<String>,
}

impl SetSetupSpindle {
    pub fn new(world: &World, setup: &str, next: Option<String>) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, setup).ok_or_else(|| CommandError::NotFound(setup.to_string()))?;
        let prev = entity
            .entity_view(world)
            .try_get::<&SetupDef>(|d| d.spindle.clone())
            .ok_or_else(|| CommandError::Invalid(format!("'{setup}' is not a setup")))?;
        if let Some(id) = next.as_deref() {
            if let Some(why) = crate::setup_spindle::invalid_id(id) {
                return Err(CommandError::Invalid(why));
            }
            let (_, machine) = crate::setup_mount::machine_of(world, Some(setup));
            let Some(machine) = machine else {
                return Err(CommandError::Invalid(format!(
                    "setup '{setup}' mounts no machine, so it has no work spindle '{id}'"
                )));
            };
            if let Some(why) = crate::setup_spindle::missing(&machine, id) {
                return Err(CommandError::Invalid(format!("setup '{setup}': {why}")));
            }
        }
        if prev == next {
            return Err(CommandError::Invalid(match next {
                None => format!("setup '{setup}' already runs on the first work spindle"),
                Some(id) => format!("setup '{setup}' already runs on work spindle '{id}'"),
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
        def.spindle = value;
        view.set(def);
    }
}

impl Command for SetSetupSpindle {
    fn apply(&self, world: &World) {
        write(world, &self.setup, self.next.clone());
    }

    fn invert(&self, world: &World) {
        write(world, &self.setup, self.prev.clone());
    }
}
