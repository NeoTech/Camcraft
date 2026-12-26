//! The stock of an earlier setup in the chuck that a transfer hands the part over from (#4599).
//!
//! The hand-over reads the block and the operations of the giving setup only. When that setup
//! states a block of its own, but the setup before it stands in the same hold on the same work
//! spindle, nothing took the workpiece out: its bar can stand round the block, and its cuts (a
//! flat, a part-off) are in the piece. The transfer is then refused by name.
//!
//! A setup before it with no work and the same block changes nothing. A different machine, work
//! spindle or part alignment is a different hold: the giving setup starts on a new block there.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md section 26).

use flecs_ecs::prelude::World;

use super::in_setup;
use crate::operation::OpParams;
use crate::setup_stock::{self, StockSource};

/// Why transfer `name` cannot give the own block of `from` away, or `None`.
pub(super) fn still_held(world: &World, name: &str, from: &str) -> Option<String> {
    let mut at = from.to_owned();
    // Each step goes to an earlier setup, so the walk ends at the first one.
    while let Some(first) = setup_stock::previous(world, &at) {
        if !one_chuck(world, &first, &at) {
            return None;
        }
        let taken = setup_stock::effective(world, &first) == Some(StockSource::FromPrevious);
        if taken || works(world, &first) || crate::stock_sim::route::blocks_differ(world, Some(&first), Some(from)) {
            return Some(format!(
                "{name}: setup '{from}' states its own stock, but the workpiece of setup '{first}' still stands in the same chuck, and a transfer reads only the stock and the operations of '{from}': put the work of '{first}' and the transfer in one setup"
            ));
        }
        at = first;
    }
    None
}

/// Does the workpiece stay in one chuck from setup `first` to setup `next`?
fn one_chuck(world: &World, first: &str, next: &str) -> bool {
    let Ok((_, machine)) = crate::stock_sim::carry::one_machine(world, first, next) else { return false };
    // A setup that names no spindle runs on the first one of its machine.
    let main = machine.as_ref().and_then(|m| m.work_spindles.first()).map(|w| w.id.clone());
    let spindle = |s: &str| crate::setup_spindle::of(world, Some(s)).or_else(|| main.clone());
    setup_stock::same_hold(world, first, next) && spindle(first) == spindle(next)
}

/// Does an operation of `setup` that is not suppressed cut?
fn works(world: &World, setup: &str) -> bool {
    super::program(world).iter().any(|(_, _, o)| !matches!(o.params, OpParams::Probe { .. }) && in_setup(world, o, setup))
}
