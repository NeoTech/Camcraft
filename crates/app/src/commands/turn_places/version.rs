//! #8811: an operation keeps the places that it stores (a hole list, a slot,
//! a tab) when a new version of its part comes in. A new mesh has no pose, so
//! nothing can say if the shape in it is turned, mirrored or moved, and a
//! hole of the same size can stand at the old place. So each new shape asks
//! for a review of the places, and the post waits. The pattern folders have
//! their own note for the direction of the copies (`pattern`, #8636).
//! Provenance: our own review note law (#8412).

use flecs_ecs::prelude::{Entity, World};

use super::in_block::Moved;
use super::{bodies, castings, finds_its_target, holds_place};
use crate::geometry::{Triangle, revision};
use crate::schema::Location;
use crate::{model, setup};

/// The review note of the operation. Only the user can clear it
/// (`MarkOperationReviewed`): an edit of the list can keep the old place.
pub const VERSION: &str = "a new version of the part came after the places were given: check the places, and pick them again if they are wrong";

/// Operations that get the note: key, and the notes before.
pub(crate) type Placed = Vec<(String, Vec<String>)>;

/// The operations that store a place which can come from the body `e`, named
/// `name`. A fixture can be the part too (a soft jaw), so its new version asks
/// where its turn asks (`Changes::model`), also in a stock that the setup of the
/// operation takes from another setup (#9827). The world has the old shape still, so the
/// `new` one is read too: a shape that comes into a casting asks as one that is in it (#9842).
/// A vise or a plate is read as one that CamCraft edits: it stays no part ([`replaced_on`]).
pub(crate) fn placed_on(world: &World, name: &str, e: &Entity, new: &[Triangle]) -> Placed {
    asked_by(world, name, e, if bodies::is_workholding(world, name) { Moved::Nothing } else { Moved::Shape(new, None) })
}

/// The operations that ask because an import makes the vise or the plate `e` steel of the
/// user: from then on it can be the part, so its `new` shape in a stock asks as that of
/// each other fixture (#9842). Nothing for a body that is no vise and no plate.
pub(crate) fn replaced_on(world: &World, name: &str, e: &Entity, new: &[Triangle]) -> Placed {
    if bodies::is_workholding(world, name) { asked_by(world, name, e, Moved::Shape(new, None)) } else { Placed::new() }
}

/// The operations that ask because one command gives the fixture `name` the `new` shape
/// and moves it `to` another place: neither the update nor the move reads that shape at
/// that place (#9842). The same shape is read by the move.
pub(crate) fn placed_at(world: &World, name: &str, new: &[Triangle], to: Location) -> Placed {
    let Some(e) = model::find_by_name(world, name) else { return Placed::new() };
    if model::geometry_signature(world, &e) == Some(revision::signature(&model::features_of_local(new))) {
        return Placed::new();
    }
    asked_by(world, name, &e, Moved::Shape(new, Some(to)))
}

fn asked_by(world: &World, name: &str, e: &Entity, new: Moved) -> Placed {
    let stocks = model::is_fixture(world, e).then(|| castings::stocks_of(world, name, new));
    let rows = setup::operation_order(world).into_iter();
    rows.filter_map(|(key, e)| {
        let op = model::operation_of(world, &e)?;
        let meta = model::operation_meta_of(world, &e);
        // The probe of the work offset finds its target again at each generation.
        if !holds_place(&op.params) || (meta.setup_work_offset_probe && finds_its_target(&op.params)) {
            return None;
        }
        let on = match &stocks {
            Some(stocks) => bodies::cuts(world, &op, name, stocks) || castings::in_carried_stock(world, &op, name, new),
            None => bodies::places_from(world, &op, name, new),
        };
        on.then_some((key, meta.needs_review))
    })
    .collect()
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
