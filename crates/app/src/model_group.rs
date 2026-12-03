//! Model groups (#4579): a named set of the document's models, so that
//! later work can treat several parts of a 2D job as one unit.
//!
//! Provenance: our own document model; grouping parts of a job is
//! general CAM practice. No vendor material consulted.
//!
//! The law: a group is a named entity that carries a `ModelGroupDef`
//! and nothing else. It is not a model. Its members are model keys. A
//! model is a member of one group at most, and groups do not nest
//! (one level only, #4580). A fixture is workholding, not a part, so it
//! is never a member.

use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::schema::ModelGroupDef;

/// The longest group name, in characters.
pub const MAX_NAME_CHARS: usize = 120;

/// The group on `entity`, if it is one.
#[must_use]
pub fn group_of(world: &World, entity: &Entity) -> Option<ModelGroupDef> {
    entity.entity_view(world).try_get::<&ModelGroupDef>(Clone::clone)
}

/// Is this named entity a model group?
#[must_use]
pub fn is_group(world: &World, entity: &Entity) -> bool {
    entity.entity_view(world).try_get::<&ModelGroupDef>(|_| ()).is_some()
}

/// Every model group, by name order.
#[must_use]
pub fn groups(world: &World) -> Vec<(String, ModelGroupDef)> {
    model::named_entities(world)
        .into_iter()
        .filter_map(|(n, e)| group_of(world, &e).map(|g| (n, g)))
        .collect()
}

/// The group that holds model `key`, if one does.
#[must_use]
pub fn group_of_member(world: &World, key: &str) -> Option<(String, ModelGroupDef)> {
    groups(world).into_iter().find(|(_, g)| g.members.iter().any(|m| m == key))
}

/// Why `key` cannot be a member of a group, if it cannot: it must be a
/// model of the document, and not a fixture.
#[must_use]
pub fn member_problem(world: &World, key: &str) -> Option<String> {
    let Some(entity) = model::find_by_name(world, key) else {
        return Some(format!("no model named '{key}'"));
    };
    if !model::is_model(world, &entity) {
        return Some(format!("'{key}' is not a model - a model group holds models only"));
    }
    if model::is_fixture(world, &entity) {
        return Some(format!("'{key}' is a fixture - a model group holds parts, not workholding"));
    }
    None
}

/// Why `name` cannot name a new group, if it cannot: empty, too long,
/// a control character. A name that an entity has is a conflict, which
/// the command reports by its own error.
#[must_use]
pub fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("a model group name must not be empty".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Some(format!("a model group name has at most {MAX_NAME_CHARS} characters"));
    }
    if name.chars().any(char::is_control) {
        return Some(format!("model group name '{}' has a control character", name.escape_debug()));
    }
    None
}
