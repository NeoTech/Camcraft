//! The workpiece of an earlier setup in the chuck of a setup that states its own stock (#4599).
//!
//! A machine with more than one work spindle holds more than one workpiece. A setup on another
//! spindle does not open the chuck of this one, so what an earlier setup left in it still stands
//! there, also when the program was at another spindle in between. The walk goes back through the
//! setups on the same spindle:
//!
//! - It ends where the chuck was emptied (a transfer with no part-off cut hands the whole part
//!   over), and at a different part alignment (a new hold).
//! - It goes past a setup on a different machine: the post writes one file for each machine, so the
//!   setups of this machine follow each other there.
//! - **A hand-over** reads the block and the operations of the giving setup only. A bar round that
//!   block, or a cut in it (a flat, a part-off), is not read: the transfer is refused by name.
//! - **A milled path** in a setup that comes back to the spindle has the same bar beside its block.
//!   No walk of the stock goes past the other spindle, so the setup is refused by name. A cut in
//!   the same block only takes stock away there.
//! - **The probe of a work offset** there would look for the face of the uncut block, so a cut in
//!   the same block refuses it too: when it is made, and at each post.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md section 26).

use flecs_ecs::prelude::World;

use super::in_setup;
use crate::operation::OpParams;
use crate::setup_stock::{self, StockSource};

/// Why transfer `name` cannot give the own block of `from` away, or `None`.
pub(super) fn still_held(world: &World, name: &str, from: &str) -> Option<String> {
    let first = held(world, from, true, false)?;
    Some(format!(
        "{name}: setup '{from}' states its own stock, but the workpiece of setup '{first}' still stands in the same chuck, and a transfer reads only the stock and the operations of '{from}': put the work of '{first}' and the transfer in one setup"
    ))
}

/// Why the stock beside the own block of `setup` is not known: the program comes back from another
/// spindle to a chuck that still holds another workpiece. With `cuts`, also the same block with a
/// cut in it: a probe would look for a face that is not there. `None` where it does not.
pub(crate) fn returned_to(world: &World, setup: &str, cuts: bool) -> Option<String> {
    if setup_stock::effective(world, setup) != Some(StockSource::Own) {
        return None;
    }
    let first = held(world, setup, cuts, true)?;
    Some(format!(
        "the workpiece of setup '{first}' still stands in the chuck of its work spindle, and the program was at another spindle since - put the work of '{setup}' in setup '{first}'"
    ))
}

/// The nearest setup before `setup` whose workpiece stands in the same chuck and is not the block
/// of `setup`. With `cuts`, the same block with a cut in it counts too. With `back`, only a setup
/// counts that the program left for another spindle since.
fn held(world: &World, setup: &str, cuts: bool, back: bool) -> Option<String> {
    let mut left = false;
    let mut at = setup.to_owned();
    // Each step goes to an earlier setup, so the walk ends at the first one.
    while let Some(first) = setup_stock::previous(world, &at) {
        let same = one_spindle(world, &first, setup);
        if same != Some(true) {
            left |= same.is_some();
        } else if !setup_stock::same_hold(world, &first, setup) || emptied(world, &first) {
            return None;
        } else if (left || !back)
            && (setup_stock::effective(world, &first) == Some(StockSource::FromPrevious)
                || (cuts && works(world, &first))
                || crate::stock_sim::route::other_workpiece(world, &first, setup))
        {
            return Some(first);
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

/// The refusal of each work-offset probe of the program on such a return, read at each post: a
/// probe can be older than the cut.
pub(crate) fn probe_problems(world: &World) -> Vec<String> {
    let of = |setup: String| {
        let probe = crate::commands::setup_probe::find_setup_probe(world, &setup)?;
        let e = crate::model::find_by_name(world, &probe)?;
        crate::model::operation_of(world, &e).filter(|o| !o.suppressed)?;
        let why = returned_to(world, &setup, true)?;
        Some(format!("{probe}: the height of the stock for 'Probe work offset' is not known: {why}"))
    };
    crate::setup::names(world).into_iter().filter_map(of).collect()
}
