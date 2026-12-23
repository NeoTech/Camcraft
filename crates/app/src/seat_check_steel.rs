//! The fixtures of one setup as `seat_check` reads them: record, place, box, outline.
//! Provenance: our own code.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

use super::{Steel, carriers};
use crate::held_stock::Foot;
use crate::{fixture, model};

/// The outline of a fixture in its own frame.
fn outline_of(world: &World, e: &flecs_ecs::prelude::Entity) -> Option<Foot> {
    let none = (f64::INFINITY, f64::NEG_INFINITY);
    let facets = model::facets_of(world, e)?;
    let points = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let (x, y) = points.fold((none, none), |(x, y), p| ((x.0.min(p.x), x.1.max(p.x)), (y.0.min(p.y), y.1.max(p.y))));
    (x.0 <= x.1 && y.0 <= y.1).then_some((x, y))
}

/// The workholding of setup `declared`.
pub(super) fn steel_of(world: &World, declared: Option<&str>) -> Vec<Steel> {
    fixture::tagged(world, declared)
        .into_iter()
        .filter_map(|(n, e)| {
            let def = fixture::def_of(world, &e)?;
            let mesh = (carriers::carry(&def) == carriers::Carry::Unknown)
                .then(|| model::world_facets(world, &e).and_then(|f| FixtureMesh::build(&f).ok()))
                .flatten();
            let at = model::transform_of(world, &e).unwrap_or_default();
            Some(Steel { name: n, def, at, solid: model::entity_world_aabb(world, &e), outline: outline_of(world, &e), mesh })
        })
        .collect()
}
