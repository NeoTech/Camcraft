//! #8811: an operation keeps the places that it stores (a hole list, a slot,
//! a tab) when a new version of its part comes in. A new mesh has no pose, so
//! nothing can say if the shape in it is turned, mirrored or moved, and a
//! hole of the same size can stand at the old place. So each new shape asks
//! for a review of the places, and the post waits. The pattern folders have
//! their own note for the direction of the copies (`pattern`, #8636).
//! Provenance: our own review note law (#8412).

use flecs_ecs::prelude::World;

use super::{Operation, SrcRef, holds_place, pattern::source_names};
use crate::stock::StockShape;
use crate::{model, setup};

/// The review note of the operation. Only the user can clear it
/// (`MarkOperationReviewed`): an edit of the list can keep the old place.
pub const VERSION: &str = "a new version of the part came after the places were given: check the places, and pick them again if they are wrong";

/// Operations that get the note: key, and the notes before.
pub(crate) type Placed = Vec<(String, Vec<String>)>;

/// The operations that store a place on one of `names` (a model and its
/// `FromModel` stock copies). `part`: the model is not a fixture.
pub(crate) fn placed_on(world: &World, names: &[String], part: bool) -> Placed {
    let rows = setup::operation_order(world).into_iter();
    rows.filter_map(|(key, e)| {
        let op = model::operation_of(world, &e)?;
        let on = source_names(world, &op).iter().any(|n| names.contains(n)) || (part && on_own_stock(world, &op));
        (on && holds_place(&op.params)).then(|| (key, model::operation_meta_of(world, &e).needs_review))
    })
    .collect()
}

/// An operation on a stock that is no copy of a model: its places can only
/// come from the part in that stock.
fn on_own_stock(world: &World, op: &Operation) -> bool {
    let stock = || model::find_by_name(world, &setup::stock_entity_name(world, op.setup.as_deref()));
    matches!(op.src, SrcRef::Stock)
        && !matches!(stock().and_then(|e| model::stock_def_of(world, &e)), Some(StockShape::FromModel { .. }))
}

/// Forward adds the note to the notes that stand then: the same update can
/// write a followed pick (#3915) before.
pub(crate) fn write_placed(world: &World, rows: &Placed, forward: bool) {
    for (key, before) in rows {
        let Some(e) = model::find_by_name(world, key) else { continue };
        let mut meta = model::operation_meta_of(world, &e);
        if !forward {
            meta.needs_review.clone_from(before);
        } else if !meta.needs_review.iter().any(|n| n == VERSION) {
            meta.needs_review.push(VERSION.to_owned());
        }
        e.entity_view(world).set(meta);
    }
}
