//! Model groups (#4579) as undoable commands: create, rename and delete
//! a group, and add or remove its member models. Deleting a group keeps
//! its models; its undo brings the group back with its members. A
//! deleted model leaves its group (`DeleteEntity`), and the undo puts it
//! back at the same place.
//! Provenance: our own document model (see `model_group`).

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::model_group::{group_of, group_of_member, member_problem, name_problem};
use crate::schema::{ModelGroupDef, Name};

/// A free, valid name for a new group, trimmed.
fn checked_name(world: &World, name: &str) -> Result<String, CommandError> {
    let name = name.trim();
    if let Some(why) = name_problem(name) {
        return Err(CommandError::Invalid(why));
    }
    if model::find_by_name(world, name).is_some() {
        return Err(CommandError::NameConflict(name.to_owned()));
    }
    if let Some(err) = super::tool::reserved(world, name) {
        return Err(err);
    }
    Ok(name.to_owned())
}

/// The group named `key`, or a refusal that names it.
fn group(world: &World, key: &str) -> Result<ModelGroupDef, CommandError> {
    let entity = model::find_by_name(world, key).ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
    group_of(world, &entity).ok_or_else(|| CommandError::Invalid(format!("'{key}' is not a model group")))
}

/// New members checked: each named once, a model of the document (not
/// a fixture, not a group), and in no group yet. `group` is the group
/// that takes them, for the refusal text.
fn checked_new_members(world: &World, group: Option<&str>, models: &[String]) -> Result<(), CommandError> {
    for (i, key) in models.iter().enumerate() {
        if models[..i].contains(key) {
            return Err(CommandError::Invalid(format!("'{key}' is named twice in the model list")));
        }
        if model::find_by_name(world, key).is_none() {
            return Err(CommandError::NotFound(key.clone()));
        }
        if let Some(why) = member_problem(world, key) {
            return Err(CommandError::Invalid(why));
        }
        if let Some((other, _)) = group_of_member(world, key) {
            return Err(CommandError::Invalid(if Some(other.as_str()) == group {
                format!("'{key}' is already in model group '{other}'")
            } else {
                format!("'{key}' is already in model group '{other}' - a model belongs to one group only")
            }));
        }
    }
    Ok(())
}

fn write_def(world: &World, key: &str, def: &ModelGroupDef) {
    if let Some(entity) = model::find_by_name(world, key) {
        entity.entity_view(world).set(def.clone());
    }
}

fn land_group(world: &World, key: &str, def: &ModelGroupDef) {
    let entity = model::find_by_name(world, key).unwrap_or_else(|| model::spawn(world, key));
    entity.entity_view(world).set(def.clone());
}

fn drop_group(world: &World, key: &str) {
    if let Some(entity) = model::find_by_name(world, key) {
        model::remove(world, &entity);
    }
}

/// Make a named model group, with no members or with `members` (group
/// order).
pub struct CreateModelGroup {
    name: String,
    def: ModelGroupDef,
}

impl CreateModelGroup {
    pub fn new(world: &World, name: &str, members: &[String]) -> Result<Self, CommandError> {
        let name = checked_name(world, name)?;
        checked_new_members(world, Some(&name), members)?;
        Ok(Self { name, def: ModelGroupDef { members: members.to_vec() } })
    }

    /// The new group's name (trimmed).
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Command for CreateModelGroup {
    fn apply(&self, world: &World) {
        land_group(world, &self.name, &self.def);
    }

    fn invert(&self, world: &World) {
        drop_group(world, &self.name);
    }
}

/// Give a model group a new name. Its members stay.
pub struct RenameModelGroup {
    from: String,
    to: String,
}

impl RenameModelGroup {
    pub fn new(world: &World, from: &str, to: &str) -> Result<Self, CommandError> {
        group(world, from)?;
        if to.trim() == from {
            return Err(CommandError::Invalid(format!("model group '{from}' already has that name")));
        }
        let to = checked_name(world, to)?;
        Ok(Self { from: from.to_owned(), to })
    }

    /// The group's new name (trimmed).
    #[must_use]
    pub fn to(&self) -> &str {
        &self.to
    }
}

fn rename(world: &World, old: &str, new: &str) {
    if let Some(entity) = model::find_by_name(world, old) {
        entity.entity_view(world).set(Name(new.to_owned()));
    }
}

impl Command for RenameModelGroup {
    fn apply(&self, world: &World) {
        rename(world, &self.from, &self.to);
    }

    fn invert(&self, world: &World) {
        rename(world, &self.to, &self.from);
    }
}

/// Delete a model group. Its models stay in the document, ungrouped.
/// The undo brings the group back with the same members.
pub struct DeleteModelGroup {
    name: String,
    def: ModelGroupDef,
}

impl DeleteModelGroup {
    pub fn new(world: &World, key: &str) -> Result<Self, CommandError> {
        let def = group(world, key)?;
        Ok(Self { name: key.to_owned(), def })
    }

    /// The members that the delete ungroups.
    #[must_use]
    pub fn members(&self) -> &[String] {
        &self.def.members
    }
}

impl Command for DeleteModelGroup {
    fn apply(&self, world: &World) {
        drop_group(world, &self.name);
    }

    fn invert(&self, world: &World) {
        land_group(world, &self.name, &self.def);
    }
}

/// One group's member list before and after.
struct GroupChange {
    name: String,
    before: ModelGroupDef,
    after: ModelGroupDef,
}

impl Command for GroupChange {
    fn apply(&self, world: &World) {
        write_def(world, &self.name, &self.after);
    }

    fn invert(&self, world: &World) {
        write_def(world, &self.name, &self.before);
    }
}

/// Add models to the end of a group's member list.
pub struct AddModelsToGroup(GroupChange);

impl AddModelsToGroup {
    pub fn new(world: &World, key: &str, models: &[String]) -> Result<Self, CommandError> {
        let before = group(world, key)?;
        if models.is_empty() {
            return Err(CommandError::Invalid(format!("name one or more models to add to model group '{key}'")));
        }
        checked_new_members(world, Some(key), models)?;
        let mut after = before.clone();
        after.members.extend(models.iter().cloned());
        Ok(Self(GroupChange { name: key.to_owned(), before, after }))
    }
}

/// Take models out of a group. They stay in the document, ungrouped.
pub struct RemoveModelsFromGroup(GroupChange);

impl RemoveModelsFromGroup {
    pub fn new(world: &World, key: &str, models: &[String]) -> Result<Self, CommandError> {
        let before = group(world, key)?;
        if models.is_empty() {
            return Err(CommandError::Invalid(format!("name one or more models to remove from model group '{key}'")));
        }
        for (i, m) in models.iter().enumerate() {
            if models[..i].contains(m) {
                return Err(CommandError::Invalid(format!("'{m}' is named twice in the model list")));
            }
            if !before.members.contains(m) {
                return Err(CommandError::Invalid(format!("'{m}' is not a member of model group '{key}'")));
            }
        }
        let after = ModelGroupDef { members: before.members.iter().filter(|m| !models.contains(m)).cloned().collect() };
        Ok(Self(GroupChange { name: key.to_owned(), before, after }))
    }
}

macro_rules! delegate {
    ($($t:ty),*) => {$(
        impl Command for $t {
            fn apply(&self, world: &World) {
                self.0.apply(world);
            }
            fn invert(&self, world: &World) {
                self.0.invert(world);
            }
        }
    )*};
}
delegate!(AddModelsToGroup, RemoveModelsFromGroup);

/// A deleted model leaves its group (`DeleteEntity`), and its undo puts
/// it back in the group at the same place.
pub(crate) struct GroupMemberDrop(GroupChange);

impl GroupMemberDrop {
    pub(crate) fn of(world: &World, key: &str) -> Option<Self> {
        let (name, before) = group_of_member(world, key)?;
        let after = ModelGroupDef { members: before.members.iter().filter(|m| *m != key).cloned().collect() };
        Some(Self(GroupChange { name, before, after }))
    }

    pub(crate) fn write(&self, world: &World, forward: bool) {
        if forward {
            self.0.apply(world);
        } else {
            self.0.invert(world);
        }
    }
}
