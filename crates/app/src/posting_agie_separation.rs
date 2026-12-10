//! The separation requirement of the native Classic Cut 2S post, read before the post step (#6384).
//! The limit is `camcraft_post::agie::separation`, the one function that the export refuses with;
//! this reads the option as the post would and names the same refusal. Provenance: our own code.

use flecs_ecs::prelude::World;

use super::{POST, is_native};
use crate::operation::{OpParams, SrcRef, WireSide};
use crate::{model, posting, setup};

/// A job that the Classic Cut 2S post would refuse for its separation cut length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeparationGap {
    /// The setup of the job (`""`: the implicit setup).
    pub setup: String,
    /// The post's own refusal text.
    pub cause: String,
}

/// Whether the one active Wire Contour is a clamped open cutoff (a selected edge, left or right).
fn is_open_cut(op: &crate::schema::Operation) -> bool {
    matches!(
        (&op.params, &op.src),
        (OpParams::WireContour(w), SrcRef::Selection(_)) if matches!(w.side, WireSide::Left | WireSide::Right)
    )
}

/// The refusal that the Classic Cut 2S post would give for the separation of the active Wire Contour
/// operations, when that post is chosen for their setup. `None`: another post, no such job, an option
/// that is not readable here (the post step names it), or a separation that the job accepts.
#[must_use]
pub fn separation_gap(world: &World) -> Option<SeparationGap> {
    let ops: Vec<_> = setup::operation_order(world)
        .into_iter()
        .filter_map(|(_, e)| model::operation_of(world, &e))
        .filter(|op| !op.suppressed && matches!(op.params, OpParams::WireContour(_)))
        .collect();
    let first = ops.first()?;
    let setup = first.setup.as_deref();
    let post = posting::post_of_setup(world, setup);
    if !is_native(&post) {
        return None;
    }
    let options = posting::program_options_for_script(world, posting::builtin_post_text(POST).ok()?, Some(&post), setup, None).ok()?;
    let have = options.get("separationLengthMm")?.as_f64()?;
    // A lone open cutoff needs zero; everything else (a punch, a die, a group) is closed.
    let open = matches!(ops.as_slice(), [op] if is_open_cut(op));
    let cause = camcraft_post::agie::separation::check(open, have).err()?;
    Some(SeparationGap { setup: setup.unwrap_or_default().to_owned(), cause })
}
