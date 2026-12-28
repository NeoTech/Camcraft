//! What a new operation starts from (flow slice 12; slice 12e: the part's own
//! pockets, slots and circles in `seed_model`). A new 2D Contour never takes
//! the outline of the stock, a cut that nobody asked for: it waits for a
//! pick. A new Engrave and a new Trace cut a depth below their top, not down
//! to the bottom of the model; a new Drill, Bore or Thread stands over the
//! stock that stands there.
//!
//! Provenance: our own defaults; that a CAM operation proposes what the part
//! offers and waits for a pick where it offers nothing is public practice,
//! behaviour only.

use flecs_ecs::prelude::World;

use crate::machining2d::GenError;
use crate::schema::Operation;

use super::{Height, OpParams, OpType, SrcRef};

/// The source of an operation of `kind` on which nothing is picked: a new one,
/// or one whose last pick was taken out. Flow slice 12e (O1, O2): a kind that
/// needs a place on the part (a contour, a pocket, a slot, a circle) waits for
/// one pick; it never cuts the stock outline or fixed coordinates.
#[must_use]
pub fn unpicked_source(kind: OpType) -> SrcRef {
    match kind {
        OpType::Contour | OpType::Pocket | OpType::Adaptive2D | OpType::Offset2D | OpType::Slot | OpType::Circular => {
            SrcRef::Selection(Vec::new())
        }
        _ => SrcRef::Stock,
    }
}

/// The refusal of an operation that waits for its picks, on the field that
/// takes them: one line that says what to pick.
pub(super) fn nothing_picked(op: &Operation) -> Option<GenError> {
    if !matches!(&op.src, SrcRef::Selection(items) if items.is_empty()) {
        return None;
    }
    let what = match op.params {
        OpParams::Contour { .. } => "no geometry is picked yet: pick the edges or the faces to cut, or choose a whole model as the source",
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. } => {
            "no pocket is picked yet: pick the floor of the pocket, or the edges of the area to clear"
        }
        OpParams::Slot { .. } => "no slot is picked yet: pick the floor or the walls of the slot",
        OpParams::Circular { .. } => "no circle is picked yet: pick a round edge or a round floor",
        _ => return None,
    };
    Some(GenError::invalid_field(what, SOURCE_FIELD))
}

/// The row of the operation page that says what an operation cuts.
const SOURCE_FIELD: &str = "Source";

/// Bring a NEW operation of `setup` to the part it stands on: the marking
/// kinds cut a depth, and a Drill, a Bore or a Thread stands over the stock
/// that stands there. No other kind changes.
pub fn seed_for_part(world: &World, setup: Option<&str>, params: &mut OpParams) {
    marking_depth(params);
    super::seed_model::standing_top(world, setup, params);
}

/// O11 (provisional): a new Engrave cuts 0.200 and a new Trace 0.300
/// below the top it runs on, not down to the bottom of the model: the
/// bottom is the top's own reference less the depth, so the page reads it
/// as a Depth.
fn marking_depth(params: &mut OpParams) {
    let (top, bottom, depth) = match params {
        OpParams::Engrave { top_z, bottom_z, .. } => (*top_z, bottom_z, ENGRAVE_DEPTH),
        OpParams::Trace { top_z, bottom_z, .. } => (*top_z, bottom_z, TRACE_DEPTH),
        _ => return,
    };
    *bottom = Height::of(top.reference, top.offset - depth);
}

/// The depth (mm) of a new Engrave (ops proposal 3.2).
pub const ENGRAVE_DEPTH: f64 = 0.2;
/// The depth (mm) of a new Trace (ops proposal 3.2).
pub const TRACE_DEPTH: f64 = 0.3;

#[cfg(test)]
#[path = "seed_part_tests.rs"]
mod tests;
