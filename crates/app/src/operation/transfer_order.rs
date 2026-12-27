//! The place of a Transfer operation in the program (#7357): each hand-over that leaves a chuck
//! closed on nothing, a spindle at work with no part, or a spindle with two parts, by name.
//! The command door and the program gate read [`problems`]; only the gate reads [`gate`].
//!
//! ## The laws here
//!
//! - **The part goes to the next setup.** The setups run in order and the carry of the kept piece
//!   reads the setup directly ahead. A receiving setup that stands ahead of the giving one has
//!   run already; one that stands further behind would start with no check of the piece.
//! - **An empty spindle does no work.** A transfer with no part-off cut hands over the whole part.
//! - **A full spindle takes no second part.** Only `unload` frees the receiving spindle. A spindle
//!   that a part was cut off in still holds the bar.
//! - **A piece is handed over once.** Its place and length are read from the giving setup's own
//!   stock, so a setup that took the piece from the one before it cannot hand it on.
//! - **The receiving setup starts from the piece.** With work in it, its own stock would be cut
//!   in place of the part that the chuck holds, and no check of the grip would run.
//! - **The withdraw moves.** A withdraw at the pick-off leaves the piece where the blade cuts.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md), from general sub-spindle
//! practice. No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::operation::{OpParams, TransferOp};
use crate::schema::Operation;
use crate::setup_stock::{self, StockSource};

/// The least way (mm) that a withdraw moves the receiving spindle.
const WITHDRAW_MIN: f64 = 1e-3;

/// The operations in program order that are not suppressed.
fn active(world: &World) -> Vec<(String, Operation)> {
    crate::setup::operation_order(world)
        .into_iter()
        .filter_map(|(n, e)| crate::model::operation_of(world, &e).filter(|o| !o.suppressed).map(|o| (n, o)))
        .collect()
}

/// What the chuck of work spindle `id` is closed on when transfer `name` would open it, and what to
/// change; `None` when it is empty. A cut in a setup on that spindle needs a workpiece in it, and
/// only a transfer that hands the whole part over, or one that unloads, leaves it empty.
fn held_at(world: &World, name: &str, id: &str, spindle: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let on = |s: &str| spindle(s).as_deref() == Some(id);
    let mut held = None;
    for (n, o) in active(world).into_iter().take_while(|(n, _)| n != name) {
        let home = crate::setup::effective(world, o.setup.as_deref()).filter(|s| on(s));
        match &o.params {
            OpParams::Transfer(p) if on(&p.to_setup) => {
                held = (!p.unload).then(|| {
                    format!("the part that the transfer '{n}' gave it - its chuck cannot take a second one: delete or suppress one of the two transfers")
                });
            }
            OpParams::Transfer(p) if home.is_some() => {
                held = p.part_off.is_some().then(|| {
                    format!("the bar that the transfer '{n}' cut the part off - opening its chuck would drop the bar: hand the part to a spindle that is empty")
                });
            }
            _ => {
                if let (Some(s), None) = (home, &held) {
                    held = Some(format!(
                        "the workpiece that '{n}' cuts in setup '{s}' - opening its chuck would drop it: hand the part to a spindle that is empty"
                    ));
                }
            }
        }
    }
    held
}

/// What only the program gate says of transfer `name` of setup `from`: a new transfer starts with
/// both Z at 0, the stock of a setup can follow the transfer only when the transfer is made, and a
/// copy of a transfer names the same setup until it is edited. `spindle` gives the work spindle of
/// a setup.
pub(super) fn gate(world: &World, name: &str, from: Option<&str>, t: &TransferOp, spindle: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut out = Vec::new();
    let way = (t.withdraw_z - t.pickoff_z).abs();
    if way.is_finite() && way < WITHDRAW_MIN {
        out.push(format!(
            "{name}: the transfer's pick-off Z and withdraw Z are both {} mm - the receiving spindle would not move away with the part: set the pick-off to where its chuck grips, and the withdraw clear of the bar",
            t.pickoff_z
        ));
    }
    let to = t.to_setup.as_str();
    let taker = spindle(to);
    if let Some(id) = taker.as_deref()
        && let Some(why) = held_at(world, name, id, spindle)
    {
        out.push(format!("{name}: work spindle '{id}' still holds {why}"));
    }
    if let Some(from) = from {
        out.extend(crate::transfer_carry::second_hand(world, name, from));
        // The blade cuts beside the receiving jaws, also when no later operation reads the piece.
        out.extend(crate::transfer_carry::cut_problem(world, name, from, t));
    }
    let ahead = setup_stock::previous(world, to);
    if let Some(from) = from.filter(|f| ahead.as_deref() == Some(*f)) {
        let works = active(world).iter().any(|(_, o)| crate::setup::effective(world, o.setup.as_deref()).as_deref() == Some(to));
        if works && setup_stock::between(world, from, to) == StockSource::Own {
            out.push(format!(
                "{name}: setup '{to}' starts from its own stock, not from the part that the transfer hands over - its operations are planned on a stock that the chuck does not hold: set the stock of '{to}' to what setup '{from}' leaves"
            ));
        }
    }
    out
}

/// Every reason the transfer `name` of setup `from` stands at a wrong place for its hand-over to
/// `t.to_setup`.
pub(super) fn problems(world: &World, name: &str, from: &str, t: &TransferOp) -> Vec<String> {
    let mut out = Vec::new();
    let to = t.to_setup.as_str();
    let names = crate::setup::names(world);
    let place = |s: &str| names.iter().position(|n| n == s);
    let (Some(at), Some(goal)) = (place(from), place(to)) else { return out };
    if goal < at {
        out.push(format!(
            "{name}: transfer to setup '{to}', which stands ahead of setup '{from}' in the program and has run already - move '{to}' behind '{from}'"
        ));
    } else if goal > at + 1 {
        let between = names.get(at + 1).map_or("", String::as_str);
        out.push(format!(
            "{name}: transfer to setup '{to}', but setup '{between}' runs between it and setup '{from}' - the part would wait in the chuck with no check of its stock: move '{to}' directly behind '{from}'"
        ));
    }
    let ops = active(world);
    let home = |o: &Operation| crate::setup::effective(world, o.setup.as_deref());
    // A transfer that is not made yet goes to the end of its setup.
    let here = ops
        .iter()
        .position(|(n, _)| n == name)
        .unwrap_or_else(|| ops.iter().rposition(|(_, o)| home(o).as_deref() == Some(from)).map_or(0, |i| i + 1));
    let after = ops.iter().skip(here).find(|(n, o)| n != name && home(o).as_deref() == Some(from));
    if let Some((n, _)) = after.filter(|_| t.part_off.is_none()) {
        out.push(format!(
            "{name}: the transfer has no part-off cut, so it hands the whole part over, and the operation '{n}' behind it in setup '{from}' would cut against nothing: move '{n}' ahead of the transfer, or give the transfer its part-off cut (part_off)"
        ));
    }
    out
}
