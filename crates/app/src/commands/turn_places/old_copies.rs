//! #8790: the carried stock stands on the block that the program cuts, and the
//! walk to it steps over an old copy in a setup without an operation. That copy
//! can be made from another body. The user gave the places while one of the two
//! was the stock, and a suppression changes which one it is. So nothing shows
//! which body the places belong to, and the move of each of the two asks.
//! Provenance: our own setup frame laws.

use flecs_ecs::prelude::World;

use super::bodies::{Part, part_in, standing_stocks};
use crate::operation::SrcRef;
use crate::schema::Operation;
use crate::{model, setup, setup_stock};

/// The other blocks that the stock of `op` can stand on, where they do not say
/// the same part as the [`standing_stocks`].
pub(super) fn of(world: &World, op: &Operation) -> Vec<String> {
    let at = op.setup.as_deref();
    let Some(target) = setup::effective(world, at).filter(|_| op.src == SrcRef::Stock) else { return Vec::new() };
    let blocks = setup_stock::possible_origins(world, &target).into_iter().filter(|s| setup::stock_entity(world, Some(s)).is_some());
    let mut names: Vec<_> = blocks.map(|s| setup::stock_entity_name(world, Some(&s))).collect();
    if names.len() < 2 {
        return Vec::new();
    }
    let (named, second) = standing_stocks(world, at);
    let known: Vec<_> = std::iter::once(named).chain(second).map(|n| (part_in(world, &n), n)).collect();
    names.retain(|n| {
        let part = part_in(world, n);
        known.iter().all(|(p, k)| k != n && *p != part)
    });
    names
}

/// The bodies that the old copy `stock` can be of. A box with several bodies
/// names none, so each body without a tag counts.
fn bodies_of(world: &World, stock: &str) -> Vec<String> {
    match part_in(world, stock) {
        Part::One(name) => vec![name],
        Part::Unknown(list) if list.is_empty() => {
            let parts = model::model_entities(world).into_iter().filter(|(_, e)| !model::is_fixture(world, e));
            parts.map(|(name, _)| name).collect()
        }
        Part::Unknown(list) => list,
    }
}

/// The bodies that the old copies of `op` can be of.
pub(super) fn bodies(world: &World, op: &Operation) -> Vec<String> {
    of(world, op).iter().flat_map(|stock| bodies_of(world, stock)).collect()
}
