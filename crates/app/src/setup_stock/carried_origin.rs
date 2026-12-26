//! Which setup's block the carried stock stands on (#8737): the origin
//! walk behind `setup_stock`'s carried origin readers.
//!
//! Provenance: our own design; the walk mirrors the program sim's setup
//! walk (`stock_sim_carry::step_setups` and `walk`), behaviour only. No
//! vendor implementation inspected.

use flecs_ecs::prelude::World;

use crate::setup;
use crate::setup_stock::{StockSource, effective, has_declared_stock, previous, same_hold};
use crate::stock_sim::carry::{Hop, hop};
use crate::stock_sim::route::route;

/// The setups before `target` that the program enters, each one time, in
/// program order. `None` when the program has no operation at all. A
/// suppressed operation is in the document and not in the program
/// (`active_program`), so it enters no setup. The origin walk reads this,
/// so a cache of a carried height keeps it in its key.
#[must_use]
pub fn entered_before(world: &World, target: &str) -> Option<Vec<String>> {
    let active = crate::active_program::active(world);
    if active.is_empty() {
        return None;
    }
    let order = setup::names(world);
    let at = setup::rank(&order, Some(target));
    let mut entered: Vec<String> = active
        .into_iter()
        .filter_map(|(_, e)| crate::model::operation_of(world, &e))
        .filter_map(|op| setup::effective(world, op.setup.as_deref()))
        .filter(|s| setup::rank(&order, Some(s.as_str())) < at)
        .collect();
    entered.dedup();
    Some(entered)
}

/// Whether nobody edited the block of `name`, and `name` holds the part as the
/// setup before it.
fn is_copy_in_the_same_hold(world: &World, name: &str) -> bool {
    !has_declared_stock(world, Some(name)) && previous(world, name).is_some_and(|prev| same_hold(world, &prev, name))
}

/// Each setup that [`walk`] can stop at for `target`, the nearest one first,
/// whichever operations are active. It steps over a copy only while the program
/// does not enter it, so one suppression can move the origin to another one of
/// these. Empty with its own stock.
pub(super) fn possible(world: &World, target: &str) -> Vec<String> {
    let mut stops = Vec::new();
    if effective(world, target) != Some(StockSource::FromPrevious) {
        return stops;
    }
    let mut cur = target.to_owned();
    while let Some(prev) = previous(world, &cur) {
        cur = prev;
        if effective(world, &cur) == Some(StockSource::FromPrevious) {
            continue;
        }
        stops.push(cur.clone());
        if !is_copy_in_the_same_hold(world, &cur) {
            break;
        }
    }
    stops
}

/// The carried origin of a `StockSource::FromPrevious` setup: the setup
/// whose own stock block the carried read stands on, with the target
/// setup. `None` when the setup uses its own stock or the carried chain
/// has no end. `require_valid_carry` refuses when an edge from the origin
/// to the target is not one the program sim takes: not a carry, and not a
/// clip between two setups on one machine.
///
/// The walk goes back while a setup carries, and stops at the first setup
/// that starts its own block. One such setup is no stop (#8737): the
/// program does not enter it, it holds the part as the one before it, and
/// its block is a copy that nobody edited. It cuts nothing and the user
/// stated nothing in it, so it passes through what it received. A block
/// that the user set stops the walk, entered or not: a height must not go
/// under a block the user stated. "Its own stock" in a different hold stops
/// it too: that is a new block for the simulation (`stock_sim::route`). A
/// program without operations keeps the declared stop (#8681).
pub(super) fn walk(
    world: &World,
    setup: Option<&str>,
    require_valid_carry: bool,
) -> Option<(String, String)> {
    let target = setup::effective(world, setup)?;
    if effective(world, &target) != Some(StockSource::FromPrevious) {
        return None;
    }
    let entered = entered_before(world, &target);
    let order = setup::names(world);
    let has_block = |s: &str| setup::stock_entity(world, Some(s)).is_some();
    // The nearest copy that the walk stepped over.
    let mut copy: Option<String> = None;
    let mut cur = target.clone();
    for _ in 0..order.len() {
        if effective(world, &cur) != Some(StockSource::FromPrevious) {
            let passes = entered.as_ref().is_some_and(|list| !list.contains(&cur))
                && is_copy_in_the_same_hold(world, &cur);
            if !passes {
                break;
            }
            if copy.is_none() && has_block(&cur) {
                copy = Some(cur.clone());
            }
        }
        let Some(prev) = previous(world, &cur) else { break };
        // #8681: without operations the read stands on the edges of the
        // declared chain, and each one is verified as a carry here.
        if entered.is_none()
            && require_valid_carry
            && !matches!(hop(world, Some(prev.as_str()), Some(cur.as_str())), Ok(Hop::Carry(_)))
        {
            return None;
        }
        cur = prev;
    }
    // No setup behind the copy has a block: the copy is the block.
    if !has_block(&cur)
        && let Some(copy) = copy
    {
        cur = copy;
    }
    if cur == target || effective(world, &cur) == Some(StockSource::FromPrevious) {
        return None;
    }
    // The edges to verify are the neighbours of the list: the origin, the
    // setups the program enters after it, the target. The origin is in the
    // list also when the program does not enter it, so at least one edge is
    // always checked. The setups on each edge are the ones the sim passes
    // (`stock_sim::route`). The answer is the sim's own (`stock_sim_carry::hop`):
    // a carry, or a clip on one machine (#404), goes on, and each other
    // answer refuses (fail closed). An edge before the origin leaves the
    // origin's own block untouched and is not read.
    if let (true, Some(entered)) = (require_valid_carry, entered) {
        let at = setup::rank(&order, Some(cur.as_str()));
        let mut list = vec![cur.clone()];
        list.extend(entered.into_iter().filter(|s| setup::rank(&order, Some(s.as_str())) > at));
        list.push(target.clone());
        for pair in list.windows(2) {
            let mut from = Some(pair[0].clone());
            for to in route(world, from.as_deref(), Some(&pair[1])) {
                match hop(world, from.as_deref(), to.as_deref()) {
                    Ok(Hop::Carry(_) | Hop::Clip) => from = to,
                    _ => return None,
                }
            }
        }
    }
    Some((cur, target))
}
