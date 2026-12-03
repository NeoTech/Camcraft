//! The file mirror of a model group (#4579).
//! Provenance: our own project format.
//!
//! A group is an entity row of kind `group` carrying this payload. No
//! version rung, the #3012 pattern-folder law: a document without
//! groups writes no such row, so its bytes are unchanged, and a reader
//! from before #4579 meets a kind word it does not know and refuses the
//! file by name (serde's "unknown variant `group`") - never a silent
//! load that loses the groups.

use serde::{Deserialize, Serialize};

use super::*;
use crate::schema::ModelGroupDef;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ModelGroupDto {
    /// Member model keys, in group order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
}

/// The payload for a group row, `None` on every other entity. A member
/// that is no longer a model of the document (a path that removed it
/// without `DeleteEntity`) is left out with a logged diagnostic: the
/// file stays loadable, and the load law below refuses no saved file.
pub(super) fn collect(world: &World, entity: &flecs_ecs::prelude::Entity) -> Option<ModelGroupDto> {
    let def = crate::model_group::group_of(world, entity)?;
    let members = def
        .members
        .into_iter()
        .filter(|m| {
            let live = model::find_by_name(world, m).is_some_and(|e| model::is_model(world, &e));
            if !live {
                tracing::warn!("model group: member '{m}' is no longer a model of the document; not saved");
            }
            live
        })
        .collect();
    Some(ModelGroupDto { members })
}

/// The group rows' structural law, run before any world write: the
/// payload rides a `group` row and nothing else; the row is named,
/// carries nothing but it, and names each member once.
pub(super) fn validate(dto: &EntityDto, kind: EntityKind) -> Result<(), ProjectError> {
    let is_group = matches!(kind, EntityKind::Group);
    if dto.group.is_some() != is_group {
        return Err(corrupt(format!(
            "'{}' {}",
            dto.name,
            if is_group { "is a model group without its member list" } else { "carries a member list but is not a model group" }
        )));
    }
    let Some(g) = &dto.group else {
        return Ok(());
    };
    if let Some(why) = crate::model_group::name_problem(&dto.name) {
        return Err(corrupt(format!("model group '{}': {why}", dto.name.escape_debug())));
    }
    let carries_more = dto.facets.is_some()
        || dto.stock.is_some()
        || dto.tool.is_some()
        || dto.operation.is_some()
        || dto.setup.is_some()
        || dto.entry.is_some()
        || dto.pattern.is_some()
        || dto.sketch.is_some();
    if carries_more {
        return Err(corrupt(format!("'{}' is a model group, not a solid, tool, operation, setup or list row", dto.name)));
    }
    for (i, m) in g.members.iter().enumerate() {
        if m.is_empty() || g.members[..i].contains(m) {
            return Err(corrupt(format!("model group '{}' names an empty or repeated member", dto.name)));
        }
    }
    Ok(())
}

/// The membership law over the whole file, run before any world write:
/// each member is a model row of the file, and a model is a member of
/// one group only. The commands refuse both; a hand-edited file must
/// not state them.
pub(super) fn validate_members(entities: &[EntityDto]) -> Result<(), ProjectError> {
    let mut owner: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    for dto in entities {
        let Some(g) = &dto.group else { continue };
        for m in &g.members {
            let is_model = entities.iter().any(|e| e.name == *m && e.kind.unwrap_or(EntityKind::Model) == EntityKind::Model);
            if !is_model {
                return Err(corrupt(format!("model group '{}' names member '{m}', which is not a model of this file", dto.name)));
            }
            if let Some(other) = owner.insert(m.as_str(), dto.name.as_str()) {
                return Err(corrupt(format!(
                    "model '{m}' is a member of model groups '{other}' and '{}' - a model belongs to one group only",
                    dto.name
                )));
            }
        }
    }
    Ok(())
}

/// Land a group row (validated already).
pub(super) fn apply(world: &World, entity: &flecs_ecs::prelude::Entity, dto: Option<ModelGroupDto>) -> Result<(), ProjectError> {
    let g = dto.ok_or_else(|| corrupt("model group entity without its member list"))?;
    entity.entity_view(world).set(ModelGroupDef { members: g.members });
    Ok(())
}
