//! The separation requirement of the native Classic Cut 2S post, read before the post step (#6384).
//! The limit is `camcraft_post::agie::separation`, the one function that the export refuses with;
//! this reads the option as the post would and names the same refusal. Provenance: our own code.

use flecs_ecs::prelude::World;

use super::{POST, is_native};
use crate::operation::{OpParams, SrcRef, WireSide};
use crate::post::options::OptionValue;
use crate::schema::PostRef;
use crate::{model, posting, setup, setup_post_options};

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

/// One Wire Contour operation, as far as the check reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OpInput {
    name: String,
    suppressed: bool,
    open: bool,
    setup: Option<String>,
}

/// Everything that [`separation_gap`] reads: the Wire Contour operations (name, suppressed, open cut,
/// setup), the post of the first active operation's setup, and the stored separation option of that post.
/// A display cache keys on this value, never on the edit revision alone. The post's own default is a
/// constant of the built-in script, so it is no input.
///
/// A program that spreads its Wire Contours over several setups is refused by the post itself ("the works
/// of a group must use the same setup"); the check names the setup of the first active operation only.
#[derive(Clone, Debug, PartialEq)]
pub struct SeparationInputs {
    ops: Vec<OpInput>,
    post: Option<PostRef>,
    chosen: Option<OptionValue>,
}

impl SeparationInputs {
    fn first_active(&self) -> Option<&OpInput> {
        self.ops.iter().find(|op| !op.suppressed)
    }
}

/// Read the inputs of the check: a walk over the operations and two small lookups.
#[must_use]
pub fn separation_inputs(world: &World) -> SeparationInputs {
    let ops: Vec<OpInput> = setup::operation_order(world)
        .into_iter()
        .filter_map(|(name, e)| {
            let op = model::operation_of(world, &e)?;
            matches!(op.params, OpParams::WireContour(_)).then(|| OpInput {
                name,
                suppressed: op.suppressed,
                open: is_open_cut(&op),
                setup: op.setup.clone(),
            })
        })
        .collect();
    let mut inputs = SeparationInputs { ops, post: None, chosen: None };
    if let Some(first) = inputs.first_active() {
        let setup = first.setup.clone();
        let post = posting::post_of_setup(world, setup.as_deref());
        if is_native(&post) {
            inputs.chosen = setup_post_options::script_for_post(world, setup.as_deref(), &post).get("separationLengthMm").cloned();
        }
        inputs.post = Some(post);
    }
    inputs
}

/// The refusal that the Classic Cut 2S post would give for the separation of the active Wire Contour
/// operations, when that post is chosen for their setup. `None`: another post, no such job, an option
/// that is not readable here (the post step names it), or a separation that the job accepts.
#[must_use]
pub fn separation_gap(world: &World) -> Option<SeparationGap> {
    separation_gap_of(world, &separation_inputs(world))
}

/// [`separation_gap`] for inputs that were read already.
#[must_use]
pub fn separation_gap_of(world: &World, inputs: &SeparationInputs) -> Option<SeparationGap> {
    let first = inputs.first_active()?;
    let setup = first.setup.as_deref();
    let post = inputs.post.as_ref().filter(|p| is_native(p))?;
    let options = posting::program_options_for_script(world, posting::builtin_post_text(POST).ok()?, Some(post), setup, None).ok()?;
    let have = options.get("separationLengthMm")?.as_f64()?;
    // A lone open cutoff needs zero; everything else (a punch, a die, a group) is closed.
    let mut active = inputs.ops.iter().filter(|op| !op.suppressed);
    let open = matches!((active.next(), active.next()), (Some(op), None) if op.open);
    let cause = camcraft_post::agie::separation::check(open, have).err()?;
    Some(SeparationGap { setup: setup.unwrap_or_default().to_owned(), cause })
}
