//! #8908: the way down of a raised setup probe, read again at each post. The path is
//! made for the blocks of that time, and a later edit of a block in an earlier setup
//! with no operation does not make it stale. So each path of a setup probe that a raise
//! made is read by the rule of the generation ([`super::probe_way_down`]) against the
//! document as it is now, in the gate that each post, the preview and verify go through.
//!
//! - **What is raised** comes from the path (one plain touch) and its heights, not from a
//!   mark in it. So it holds for a file that was opened, and for a path of an earlier build.
//! - **Refused** is each raised way that is not clear, or that cannot be read. A new path
//!   is then made for the blocks of today.
//! - **Only one plain touch** is raised ([`super::probe_plain`]), so no other path is read
//!   here: a boss has touches at several places, and each is under the top of the boss.
//! - **A plain path that `main` makes too is not raised**: one from the clearance of the user,
//!   or from the margin over the stock that the probe touches. An edit of the mode makes the
//!   path stale; only a changed file calls it current for another mode. `main` posts that
//!   file, so the clearance of the other mode counts too, and a start over it is a raise
//!   only where stock refuses that clearance.
//!
//! Provenance: our own design over our own stock laws.

use flecs_ecs::prelude::{Entity, World};

use super::job::setup_probe_aim::is_setup_probe;
use super::{probe_plain, probe_way_down::{self, Way}};
use super::{OpStatus, Operation};
use crate::cl::Toolpath;
use crate::commands::setup_probe::{OVER_STOCK, room::TOUCHES};
use crate::tools::Tool;
use crate::{model, setup_stock};

/// The refusals of the program: at most one for each setup.
#[must_use]
pub(crate) fn problems(world: &World) -> Vec<String> {
    crate::active_program::active(world).iter().filter_map(|(name, e)| problem(world, name, e)).collect()
}

fn problem(world: &World, name: &str, e: &Entity) -> Option<String> {
    if !is_setup_probe(world, name) {
        return None;
    }
    let (op, cache) = (model::operation_of(world, e)?, model::toolpath_of(world, e)?);
    let way = probe_plain::way(&cache.path)?;
    if free(world, name, &op, (&cache.path, &way)) || super::status_of(world, e) != OpStatus::Ok {
        return None;
    }
    Some(format!(
        "operation {name}: its clearance went over the stock beside its block, to Z{:.3}, and from there the way down to its touch at Z{:.3} is not clear of the stock that stands in its setup now - generate it again",
        way.start, way.touch.z
    ))
}

/// Whether the way starts where it does with no raise, or is clear.
fn free(world: &World, name: &str, op: &Operation, (path, way): (&Toolpath, &Way)) -> bool {
    let setup = op.setup.as_deref();
    // A height that does not resolve is not known, so the way is read.
    let asked = super::resolve_params(world, setup, Some(&op.src), &op.params).map_or(f64::NEG_INFINITY, |h| h.clearance);
    let unraised = asked.max(way.touch.z + OVER_STOCK);
    if way.start <= unraised + TOUCHES {
        return true;
    }
    let tool = model::find_by_name(world, &op.tool)
        .and_then(|e| crate::tool_body::judged(world, &e, model::tool_of(world, &e)?).ok())
        .map(|(tool, _)| tool);
    let Some(tool) = tool else { return false };
    if probe_way_down::is_clear(world, name, setup, &tool, way).unwrap_or(false) {
        return true;
    }
    // With no cut in the stock at the touch, the margin is the one over the whole block.
    let block = setup_stock::effective_stock_aabb(world, setup).map_or(f64::NEG_INFINITY, |b| b.max.z + OVER_STOCK);
    if way.start <= block + TOUCHES && !cuts_made_the_touch(world, name, setup, &tool) {
        return true;
    }
    // Only a changed file has a plain path for another mode. Its clearance can be lower than
    // the one that made the path. With no stock that refuses it, no raise made the path.
    !crate::commands::turn_places::finds_its_target(&op.params)
        && super::first_traverse_live::stock_over(world, name, op, &probe_plain::starting_at(path, unraised)).is_none()
}

/// Whether cuts before it made the height of the touch in a stock that the setup takes,
/// so that the generation goes over the touch and not over the block.
fn cuts_made_the_touch(world: &World, name: &str, setup: Option<&str>, tool: &Tool) -> bool {
    let tool_r = tool.diameter * 0.5;
    let takes = super::carried_stock::judged(world, name, setup, tool_r).map_or(true, |j| j.incoming.is_some());
    let cut = || {
        crate::rest::cuts_ahead(world, name, setup)
            || crate::rest::carried_placed_digest(world, name, setup).is_some()
            || crate::rest::standing_stock(world, name, setup, tool_r, crate::stock_sim::TiltRead::Exact).map_or(true, |grid| grid.is_some())
    };
    takes && cut()
}
