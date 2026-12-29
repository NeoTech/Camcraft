//! The solids that a leaning shank or holder can meet, for
//! `VerifyContext::stack_solids`. The verify's other laws may read a box: the
//! block of a setup that takes the stock of an earlier one is the upright box
//! round it, and for a part that lies turned that box stands far over the
//! stock's own slope. Here the stock is read as it is: the raw block of the
//! setup the carry begins at, turned into this setup's frame. What the setups
//! between cut from it only makes it smaller.
//!
//! Provenance: our own reading of our own stock records.

use crate::geometry::{Aabb, Triangle, cube};
use crate::setup_stock;
use flecs_ecs::prelude::World;

/// The stock `setup` can meet, as closed solids in the setup's frame: the
/// stock it stands on, and - beside a carried one - the block it declares
/// itself (#9073: declared material is present; an unedited copy declares
/// none). Empty when one of them has no facets, or the carry is refused: no
/// solid, no proof.
pub(super) fn of(world: &World, setup: Option<&str>, analytic: bool) -> Vec<Vec<Triangle>> {
    let on = setup_stock::effective_stock_facets(world, setup);
    let mut stock = vec![on.and_then(|s| round_as_box(s, analytic, || setup_stock::effective_stock_aabb(world, setup)))];
    if setup_stock::uses_carried_stock(world, setup) && setup_stock::has_declared_stock(world, setup) {
        let own = crate::setup::stock_entity(world, setup).and_then(|e| crate::model::world_facets(world, &e));
        // Its shape is not asked: a model of its own reads as its box too.
        stock.push(own.and_then(|s| round_as_box(s, true, || crate::model::stock_world_aabb_for(world, setup))));
    }
    stock.into_iter().collect::<Option<_>>().unwrap_or_default()
}

/// `facets`, or their box `aabb` for a declared round: its mesh stands inside
/// its true circle. A declared box has 12 facets, a round has more.
fn round_as_box(facets: Vec<Triangle>, analytic: bool, aabb: impl FnOnce() -> Option<Aabb>) -> Option<Vec<Triangle>> {
    if analytic && facets.len() > 12 {
        return aabb().map(|b| cube(b.min, b.max).facets.to_vec());
    }
    Some(facets)
}

/// `stock` ([`of`]) with the op's own material `part`, or nothing where the
/// stock is not known or its chord error is not (#1056).
pub(super) fn solids<'a>(stock: &'a [Vec<Triangle>], fidelity_known: bool, part: &'a [Triangle]) -> Vec<&'a [Triangle]> {
    if stock.is_empty() || !fidelity_known {
        return Vec::new();
    }
    stock.iter().map(Vec::as_slice).chain((!part.is_empty()).then_some(part)).collect()
}
