//! Which fixtures the toolpath of an operation is known clear of, for the
//! viewport: a fixture fades only when it was judged against a path that is
//! up to date and no hit was found. A fixture that was added or moved after
//! the path was made is judged here again, now, against that path: the same
//! single-fixture replay with the post gate's laws that `fixture_struck` runs.
//! A path that is out of date, an operation that was not generated, or a hit
//! that no single fixture reproduces, answers "none": the view keeps every
//! fixture solid, as before. Display only: nothing here is a command.
//! Provenance: our own composition of the existing workholding laws; no
//! vendor material consulted.

use std::hash::{Hash, Hasher};

use flecs_ecs::prelude::World;

use crate::fixture::{self, FixtureBox, MeshedFixture};
use crate::model;
use crate::operation::{self, OpStatus};
use crate::verify::Warning;

/// The longest path that the view replays. The replay runs on the window's thread (a worker needs a copy of
/// the whole document), about 0.75 ms for each 1,000 moves and fixture in a release build: a longer path gives
/// no verdict, and every fixture stays solid.
pub const MAX_MOVES: usize = 50_000;

fn digest(parts: impl FnOnce(&mut std::collections::hash_map::DefaultHasher)) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts(&mut h);
    h.finish()
}

fn debug_of(h: &mut impl Hasher, v: &impl std::fmt::Debug) {
    format!("{v:?}").hash(h);
}

/// What the replay of the path of `op_name` reads, as one number: the verdict of [`clear_of`] is the same while
/// it is the same. Taken from the inputs of the replay, one part each:
///
/// - the cached path (its stored signature and length) and its warnings, and whether it is up to date;
/// - the operation (its parameters, tool name, setup, smoothing) and the setup's name;
/// - the tool record, its holder body and its drawn neck;
/// - the machine of the setup (its housing, axes and rotaries);
/// - each fixture of the setup: its name, its definition (fixed or turning), its shape (its facets), its pose
///   (its transform and its box in the world), and the table box.
///
/// A document change that none of these see leaves the number as it was.
#[must_use]
pub fn clear_key(world: &World, op_name: &str) -> u64 {
    digest(|h| {
        op_name.hash(h);
        let Some(e) = model::find_by_name(world, op_name) else { return };
        let Some(op) = model::operation_of(world, &e) else { return };
        (operation::status_of(world, &e) == OpStatus::Ok).hash(h);
        debug_of(h, &op);
        model::with_toolpath(world, &e, |tp| {
            tp.path_sig().hash(h);
            tp.path.len().hash(h);
            debug_of(h, &tp.warnings);
        })
        .hash(h);
        if let Some(t) = model::find_by_name(world, &op.tool) {
            debug_of(h, &model::tool_of(world, &t));
            debug_of(h, &crate::tool_body::body_of(world, &t));
            if let Some(def) = model::tool_of(world, &t) {
                debug_of(h, &crate::tool_cutter::neck_of(world, &t, &def));
            }
        }
        debug_of(h, &crate::machine::of_setup(world, op.setup.as_deref()));
        debug_of(h, &crate::smoothing::deviation_of(world, &op));
        debug_of(h, &fixture::table_box(world, op.setup.as_deref()));
        for (name, entity) in fixture::tagged(world, op.setup.as_deref()) {
            name.hash(h);
            debug_of(h, &fixture::def_of(world, &entity));
            // The shape.
            if let Some(tris) = model::facets_of(world, &entity) {
                tris.len().hash(h);
                for t in tris.iter() {
                    for q in [t.a, t.b, t.c] {
                        (q.x.to_bits(), q.y.to_bits(), q.z.to_bits()).hash(h);
                    }
                }
            }
            // The pose.
            debug_of(h, &model::transform_of(world, &entity));
            debug_of(h, &model::entity_world_aabb(world, &entity));
        }
    })
}

/// The tagged fixtures of the setup of operation `op_name` that a replay of
/// its cached path finds clear, in name order. The machine table is never
/// listed (it is not drawn). A path of more than [`MAX_MOVES`] moves gives
/// none: no verdict.
#[must_use]
pub fn clear_of(world: &World, op_name: &str) -> Vec<String> {
    let Some(e) = model::find_by_name(world, op_name) else { return Vec::new() };
    let Some(op) = model::operation_of(world, &e) else { return Vec::new() };
    if op.suppressed || operation::status_of(world, &e) != OpStatus::Ok {
        return Vec::new();
    }
    // The length first: a long path is not cloned.
    if model::with_toolpath(world, &e, |tp| tp.path.len()).is_none_or(|n| n == 0 || n > MAX_MOVES) {
        return Vec::new();
    }
    let Some(cache) = model::toolpath_of(world, &e) else { return Vec::new() };
    // A warned move that no single fixture reproduces: not proved clear.
    if crate::fixture_struck::struck_by(world, op_name).is_some_and(|s| !s.unresolved.is_empty()) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (name, entity) in fixture::tagged(world, op.setup.as_deref()) {
        let Some(b) = model::entity_world_aabb(world, &entity) else { continue };
        let b = FixtureBox { min: b.min, max: b.max };
        let mesh = model::world_facets(world, &entity).map(|tris| MeshedFixture::new(name.clone(), b, tris.into()));
        let fixed = fixture::def_of(world, &entity).is_some_and(|d| d.fixed);
        let Ok(hits) = crate::fixture_struck::single_fixture_hits(world, Some(&e), &op, &cache.path, &b, fixed, mesh.as_ref()) else { continue };
        if !hits.iter().any(|w| matches!(w, Warning::FixtureHit { .. })) {
            out.push(name);
        }
    }
    out
}
