//! #8738: a 2D Contour beside a "Do not touch" item has new arcs only where the arcs
//! of its path reach the machine as arcs ([`chorded`]).
//!
//! The script of the setup's post decides that too. So the stamp of such a contour has
//! a word more under a script that can post chords, and a change to or from such a
//! script reads Stale. Under every other script the contour keeps its stamp.
//!
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::cl::TiltedFrame;
use crate::schema::Operation;

/// Whether an operation can have the new arcs.
fn applies(op: &Operation) -> bool {
    matches!(op.params, OpParams::Contour { .. }) && !op.area.do_not_touch.is_empty()
}

/// Whether the arcs of an operation's path do not reach the machine as arcs, so that it
/// has no new arcs: a tilted plane has no G2/G3 (`TiltedFrame::world_path`), and the
/// setup's post script can post chords ([`posts_chords`]).
pub(in crate::operation) fn chorded(world: &World, op: &Operation, frame: Option<&TiltedFrame>) -> bool {
    applies(op) && (frame.is_some_and(|f| !f.is_upright()) || posts_chords(world, op.setup.as_deref()))
}

/// Whether the script of the setup's post names `linearizeArcs`. The name
/// is enough: a script may set it in `onOpen` from an option that only the
/// post knows. No script for a mill that we ship has it.
fn posts_chords(world: &World, setup: Option<&str>) -> bool {
    crate::posting::script_of(&crate::setup_mount::post_of(world, setup)).is_ok_and(|(_, text)| text.contains("linearizeArcs"))
}

/// Write the word of a script that can post chords into `h`.
pub(in crate::operation) fn write(world: &World, op: &Operation, h: &mut std::hash::DefaultHasher) {
    if applies(op) && posts_chords(world, op.setup.as_deref()) {
        h.write(b"contour-arc-chords-8738");
    }
}
