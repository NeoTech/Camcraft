//! #9357: the note about the block of an earlier setup that the program runs no
//! operation in. Such a setup is not in the program, so no law holds the post for
//! its block (#9164, #9220). But the hold is the same, and the document says that
//! the block is there. When a later setup comes in under its top, or goes at rapid
//! or with a probe into it, the user is told, and decides.
//!
//! What stands of the block is read as the two holding laws read it: a later own
//! stock takes the material over its own outline away.
//!
//! Provenance: our own design (`docs/decisions/9357-uncut-earlier-block.md`); no
//! vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use super::standing_path::{Met, by_setup, into_block};
use super::standing_top::{Block, blocks};
use super::standing_way::walk;
use crate::model;
use crate::posting::GateWarning;
use crate::setup_stock::effective_stock_setup;

/// The kind of the note, as a client reads it.
pub const EMPTY_SETUP_BLOCK: &str = "empty_setup_block";

/// The notes of the program: at most one for each operation and each block.
#[must_use]
pub fn warnings(world: &World) -> Vec<GateWarning> {
    let mut out = Vec::new();
    by_setup(world, |before, ops, setup| {
        let Some(((first, _), into)) = ops.first().zip(setup) else { return };
        let names = crate::setup::names(world);
        for block in blocks(world, first, into).iter().filter(|b| b.clipped) {
            let Some(name) = names.get(block.rank).filter(|name| is_empty(world, before, name)) else { continue };
            of_block(world, (name, block), before, ops, into, &mut out);
        }
    });
    out
}

/// [`warnings`] as lines, of the operations `ops` or of all.
#[must_use]
pub fn texts(world: &World, ops: Option<&[String]>) -> Vec<String> {
    texts_from(&warnings(world), ops)
}

/// Filter precomputed [`warnings`] into formatted lines for `ops` (or all when `None`).
#[must_use]
pub fn texts_from(notes: &[GateWarning], ops: Option<&[String]>) -> Vec<String> {
    let of = |w: &&GateWarning| ops.is_none_or(|o| o.contains(&w.op));
    notes.iter().filter(of).map(|w| format!("{}: {}", w.op, w.message)).collect()
}

/// Whether no operation before stands on the block of `name`: none in that setup,
/// and none in a later one that takes its stock. The simulation has it then.
fn is_empty(world: &World, before: &[(String, Entity)], name: &str) -> bool {
    !before.iter().any(|(_, e)| {
        let setup = crate::program_entry::effective_setup(world, e);
        setup.as_deref() == Some(name) || effective_stock_setup(world, setup.as_deref()).as_deref() == Some(name)
    })
}

/// Whether any suppressed operation belongs to setup `name` (or a setup that takes its stock).
fn has_suppressed_op(world: &World, name: &str) -> bool {
    crate::setup::operation_order(world).into_iter().any(|(_, e)| {
        let Some(op) = model::operation_of(world, &e).filter(|op| op.suppressed) else { return false };
        let s = crate::setup::effective(world, op.setup.as_deref());
        s.as_deref() == Some(name) || effective_stock_setup(world, s.as_deref()).as_deref() == Some(name)
    })
}

fn of_block(world: &World, (name, block): (&str, &Block), before: &[(String, Entity)], ops: &[(String, Entity)], into: &str, out: &mut Vec<GateWarning>) {
    let suppressed = has_suppressed_op(world, name);
    let mut note = |op: &str, top: f64, axis_note: &str, later_only: bool, what: &str| {
        let judged = if later_only {
            "the first rapid is judged against that block, but later moves are not"
        } else {
            "the program is not judged against that block"
        };
        let message = if suppressed {
            format!(
                "setup '{name}' has a stock block whose operations are suppressed, so {judged}: it \
                 ends at Z {}{axis_note} (uncut; a suppressed operation may lower it), and {what} - if \
                 the block is on the machine, raise the clearance above it; if it is not, unsuppress or \
                 remove the operations in setup '{name}' or remove its stock",
                mm(top)
            )
        } else {
            format!(
                "setup '{name}' has a stock block and no operation, so {judged}: it \
                 ends at Z {}{axis_note}, and {what} - if the block is on the machine, raise the \
                 clearance above it; if it is not, delete setup '{name}' or its stock",
                mm(top)
            )
        };
        out.push(GateWarning { op: op.to_owned(), kind: EMPTY_SETUP_BLOCK, message });
    };
    let mut told: Vec<String> = Vec::new();
    // The law of the first traverse holds the post for a block that it reads.
    for (op_name, e) in ops.iter().filter(|_| !block.read) {
        let (Some(op), Some(cache)) = (model::operation_of(world, e), model::toolpath_of(world, e)) else { continue };
        if let Some((height, top)) = super::first_traverse_live::low_over(world, op_name, &op, &cache.path, &block.corners) {
            let axis_note = if op.params.tilt().is_some_and(|t| t.frame().is_some_and(|f| !f.is_upright())) { " along the tool axis" } else { "" };
            note(op_name, top, axis_note, false, &format!("the first rapid comes in at Z {}, not above it", mm(height)));
            told.push(op_name.clone());
        }
    }
    // What cannot be walked or judged gives no note: this holds nothing.
    let Ok(Some(stock)) = walk(world, before, Some(into), block.rank) else { return };
    let top = block.corners.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
    for Met { op, label, why } in into_block(world, before, ops, into, &stock) {
        if !told.contains(&op) {
            let copy = if label == op { String::new() } else { format!("{label}: ") };
            note(&op, top, "", block.read, &format!("{copy}{why}"));
            told.push(op);
        }
    }
}

fn mm(v: f64) -> String {
    crate::setup_stock_copy::length(v)
}
