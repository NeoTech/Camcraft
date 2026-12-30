//! #10171: which tool path meets a body, also a body that only touches the stock. A vise that
//! holds the block is in no stock, and a slot that runs out over the side of the block goes
//! into its jaw. The check of its setup holds that program, and a tag of another setup takes
//! the body away from that check.
//! Provenance: our own composition of the fixture law of the post gate (`fixture_struck`).

use flecs_ecs::prelude::{Entity, World};

use crate::cl::transform::copies;
use crate::fixture::{self, FixtureBox, MeshedFixture};
use crate::fixture_struck::{grown, op_hits_by};
use crate::pattern_folder::{enabled_offsets, folders};
use crate::schema::Operation;
use crate::{model, model_fidelity, pole_swing, setup_align};

/// Whether the path of the operation `key` meets the body, at its own place or at a copy of its
/// pattern folder: the law of the post gate, for this one body as the setup of the operation
/// holds it. An old path counts as it is. An operation with no path has no answer yet, and a
/// path that the law cannot judge is never read as clear.
pub(super) fn meets(world: &World, (key, entity, op): (&str, &Entity, &Operation), body: &Entity) -> bool {
    let Some(cache) = model::toolpath_of(world, entity) else { return false };
    let Some(tris) = setup_align::facets_in(world, body, op.setup.as_deref()) else { return false };
    let Some(b) = setup_align::bounds(tris.iter().flat_map(|t| [t.a, t.b, t.c])) else { return false };
    let b = FixtureBox { min: b.min, max: b.max };
    // As the gate reads it: a body with a known error of its facets is its grown box alone.
    let imported = model_fidelity::chord_of(world, body);
    let error = imported.filter(|e| !model_fidelity::is_unknown(*e)).unwrap_or(0.0).max(fixture::profile_collision_chord_error(world, body));
    let mesh = (imported.is_none() && error == 0.0).then(|| MeshedFixture::new(key.to_owned(), b, tris.into()));
    let steel = [if error > 0.0 { grown(&b, error) } else { b }];
    let (turning, fixed): (&[_], &[_]) = if fixture::def_of(world, body).is_some_and(|d| d.fixed) { (&[], &steel) } else { (&steel, &[]) };
    let joints = pole_swing::mounted(world, op.setup.as_deref());
    let hits = |path: &_| op_hits_by(world, Some(entity), op, path, (turning, fixed), mesh.as_slice(), joints).map_or(true, |hits| !hits.is_empty());
    hits(&cache.path) || shifts(world, key).into_iter().any(|shift| copies(&cache.path, &[shift], 0.0).map_or(true, |path| hits(&path)))
}

/// The places of the copies that the pattern folders of the operation make.
fn shifts(world: &World, key: &str) -> Vec<[f64; 3]> {
    let own = folders(world).into_iter().filter(|(_, def)| def.members.iter().any(|m| m == key));
    own.flat_map(|(_, def)| enabled_offsets(&def)).map(|(_, shift)| shift).filter(|shift| *shift != [0.0; 3]).collect()
}
