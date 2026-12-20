//! Undoable marking flag of a jet operation (#1447): a laser, plasma or
//! waterjet op flagged as a marking pass runs before every other op of
//! its setup (`marking_first`). Its saved position in the list stays, so
//! clearing the flag puts the op back where it stood.
//!
//! Provenance: our own document model; the command pattern of `meta.rs`.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::marking_first;
use crate::model;
use crate::schema::OperationMeta;

/// Flag a jet operation as a marking pass, or clear the flag.
pub struct SetOperationMarking {
    key: String,
    before: OperationMeta,
    after: OperationMeta,
}

impl SetOperationMarking {
    /// Refused by name: an entity that is not an operation, a flag on a
    /// kind that is not a laser, plasma or waterjet profile, and a flag
    /// that the op already has.
    pub fn new(world: &World, key: &str, marking: bool) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, key).ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let op = model::operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{key}' is not an operation")))?;
        if marking && !marking_first::is_jet(&op.params) {
            return Err(CommandError::Invalid(format!(
                "'{key}' cannot be a marking pass: only a Laser Profile, Plasma Profile or Waterjet Profile marks the sheet before the cuts"
            )));
        }
        let before = model::operation_meta_of(world, &entity);
        if before.marking == marking {
            let state = if marking { "is already" } else { "is not" };
            return Err(CommandError::Invalid(format!("operation '{key}' {state} a marking pass")));
        }
        let after = OperationMeta { marking, ..before.clone() };
        Ok(Self { key: key.to_owned(), before, after })
    }
}

impl Command for SetOperationMarking {
    fn apply(&self, world: &World) {
        if let Some(e) = model::find_by_name(world, &self.key) {
            e.entity_view(world).set(self.after.clone());
        }
    }

    fn invert(&self, world: &World) {
        if let Some(e) = model::find_by_name(world, &self.key) {
            e.entity_view(world).set(self.before.clone());
        }
    }
}
