//! #8636: a new version of a part can hold its shape turned. The direction of
//! a pattern folder stays, as after a turn of the part (#8412), and a turn
//! cannot be read safely from a new mesh. So each new shape of a model marks
//! each folder as turned, as a turn of that model does (`Changes::model`), in
//! the same undo step, and the post waits for the review of the direction.
//! Provenance: our own pattern folder and review note laws.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::turn_places::{Folders, each_folder, is_workholding};
use crate::geometry::{Mesh, revision};
use crate::model;
use crate::operation::SrcRef;
use crate::schema::Operation;

/// The folders that the new `mesh` of `entity` (named `name`) asks to review.
/// The same shape again, in the model and in each of its `FromModel` stock
/// `copies`, asks nothing. A copy can hold another shape than the model of its
/// name (#7475), and the update writes the new mesh into it, so its own shape
/// counts too. A vise or a plate that no operation cuts asks nothing, as its
/// turn does (#8605); each other fixture can be the part.
pub(super) fn asked(world: &World, name: &str, entity: &Entity, copies: &[Entity], mesh: &Mesh) -> Folders {
    if model::is_fixture(world, entity) && is_workholding(world, name) && !cut(world, name, copies) {
        return Vec::new();
    }
    let folders = each_folder(world);
    if folders.is_empty() {
        return folders;
    }
    let new = revision::signature(&model::features_of_local(&mesh.facets));
    let same = |e: &Entity| model::geometry_signature(world, e) == Some(new);
    // A copy with no facets has no shape to turn.
    let copy_same = |e: &Entity| model::geometry_signature(world, e).is_none() || same(e);
    if same(entity) && copies.iter().all(copy_same) { Vec::new() } else { folders }
}

/// An operation cuts the model `name` or one of its stock `copies`.
fn cut(world: &World, name: &str, copies: &[Entity]) -> bool {
    let mut names = vec![name.to_owned()];
    names.extend(copies.iter().filter_map(|copy| model::name_of(world, copy)));
    let cuts = |op: &Operation| match &op.src {
        SrcRef::Stock => names.contains(&crate::setup::stock_entity_name(world, op.setup.as_deref())),
        SrcRef::Entity(n) => names.contains(n),
        SrcRef::Selection(items) => items.iter().any(|i| names.contains(&i.entity)),
    };
    crate::setup::operation_order(world).iter().filter_map(|(_, e)| model::operation_of(world, e)).any(|op| cuts(&op))
}
