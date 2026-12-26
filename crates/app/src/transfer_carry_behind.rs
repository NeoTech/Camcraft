//! The workpiece of an earlier setup in the chuck of a setup that states its own stock (#4599).
//!
//! A machine with more than one work spindle holds more than one workpiece. A setup on another
//! spindle does not open the chuck of this one, so what an earlier setup left in it still stands
//! there, also when the program was at another spindle in between. The walk goes back through the
//! setups on the same spindle:
//!
//! - It ends where the chuck was emptied (a transfer with no part-off cut hands the whole part
//!   over), at a different part alignment (a new hold) and at a different machine.
//! - **A hand-over** reads the block and the operations of the giving setup only. A bar round that
//!   block, or a cut in it (a flat, a part-off), is not read: the transfer is refused by name.
//! - **A milled path** in a setup that comes back to the spindle has the same bar beside its block.
//!   No walk of the stock goes past the other spindle, so the setup is refused by name. A cut in
//!   the same block only takes stock away there.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md section 26).

use flecs_ecs::prelude::World;

use super::in_setup;
use crate::operation::OpParams;
use crate::setup_stock::{self, StockSource};

/// Why transfer `name` cannot give the own block of `from` away, or `None`.
pub(super) fn still_held(world: &World, name: &str, from: &str) -> Option<String> {
    let (first, _) = held(world, from, true)?;
    Some(format!(
        "{name}: setup '{from}' states its own stock, but the workpiece of setup '{first}' still stands in the same chuck, and a transfer reads only the stock and the operations of '{from}': put the work of '{first}' and the transfer in one setup"
    ))
}

/// Why the stock beside the own block of `setup` is not known: the program comes back from another
/// spindle to a chuck that still holds another workpiece. `None` where it does not.
pub(crate) fn returned_to(world: &World, setup: &str) -> Option<String> {
    if setup_stock::effective(world, setup) != Some(StockSource::Own) {
        return None;
    }
    let (first, _) = held(world, setup, false).filter(|(_, left)| *left)?;
    Some(format!(
        "the workpiece of setup '{first}' still stands in the chuck of its work spindle, and the program was at another spindle since - put the work of '{setup}' in setup '{first}'"
    ))
}

/// The nearest setup before `setup` whose workpiece stands in the same chuck and is not the block
/// of `setup`, and whether the program was at another spindle in between. With `cuts`, the same
/// block with a cut in it counts too.
fn held(world: &World, setup: &str, cuts: bool) -> Option<(String, bool)> {
    let mut left = false;
    let mut at = setup.to_owned();
    // Each step goes to an earlier setup, so the walk ends at the first one.
    while let Some(first) = setup_stock::previous(world, &at) {
        if !one_spindle(world, &first, setup)? {
            left = true;
        } else if !setup_stock::same_hold(world, &first, setup) || emptied(world, &first) {
            return None;
        } else if setup_stock::effective(world, &first) == Some(StockSource::FromPrevious)
            || (cuts && works(world, &first))
            || crate::stock_sim::route::other_workpiece(world, &first, setup)
        {
            return Some((first, left));
        }
        at = first;
    }
    None
}

/// Are the two setups on one work spindle? `None` where they are on different machines.
fn one_spindle(world: &World, first: &str, next: &str) -> Option<bool> {
    let (_, machine) = crate::stock_sim::carry::one_machine(world, first, next).ok()?;
    // A setup that names no spindle runs on the first one of its machine.
    let main = machine.as_ref().and_then(|m| m.work_spindles.first()).map(|w| w.id.clone());
    let spindle = |s: &str| crate::setup_spindle::of(world, Some(s)).or_else(|| main.clone());
    Some(spindle(first) == spindle(next))
}

/// Does a transfer of `setup` hand its whole part over? Nothing is in the chuck then.
fn emptied(world: &World, setup: &str) -> bool {
    super::program(world).iter().any(|(_, _, o)| matches!(&o.params, OpParams::Transfer(t) if t.part_off.is_none()) && in_setup(world, o, setup))
}

/// Does an operation of `setup` that is not suppressed cut?
fn works(world: &World, setup: &str) -> bool {
    super::program(world).iter().any(|(_, _, o)| !matches!(o.params, OpParams::Probe { .. }) && in_setup(world, o, setup))
}
