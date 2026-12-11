//! The separation requirement of the native Classic Cut 2S post, read before the post step (#6384).
//! The limit is `camcraft_post::agie::separation`, the one function that the export refuses with;
//! this reads the option as the post would and names the same refusal. Provenance: our own code.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use flecs_ecs::core::WorldGet;
use flecs_ecs::prelude::World;

use super::{POST, is_native};
use crate::operation::{OpParams, SrcRef, WireSide};
use crate::post::options::OptionValue;
use crate::posting;
use crate::schema::{PostRef, PostScriptOptions, SetupDef};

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

/// One active Wire Contour operation, as far as the check reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OpInput {
    open: bool,
    setup: Option<String>,
}

/// Everything that [`separation_gap`] reads: the active (not suppressed) Wire Contour operations (open
/// cutoff or not, setup) in the world's walk order, and a fingerprint of the post state (the document's
/// post and script options, and each setup's order, own post and own script options). A display cache keys
/// on this value, never on the edit revision alone. The post's own default is a constant of the built-in
/// script, so it is no input.
///
/// A program that spreads its Wire Contours over several setups is refused by the post itself ("the works
/// of a group must use the same setup"); the check names the setup of the first active operation in the
/// walk order only.
///
/// [`SeparationInputs::same_as`] compares by reference and builds nothing, so a display can ask it on each
/// frame; [`separation_inputs`] builds the owned value and runs only when the inputs changed.
#[derive(Clone, Debug, PartialEq)]
pub struct SeparationInputs {
    ops: Vec<OpInput>,
    post_state: u64,
}

impl SeparationInputs {
    /// Whether the world still holds these inputs. No allocation, no clone: a walk over the operations
    /// and over the setups, hashing and comparing in place.
    #[must_use]
    pub fn same_as(&self, world: &World) -> bool {
        if post_state(world) != self.post_state {
            return false;
        }
        let (mut at, mut same) = (0usize, true);
        walk_active(world, |open, setup| {
            same &= self.ops.get(at).is_some_and(|o| o.open == open && o.setup.as_deref() == setup);
            at += 1;
        });
        same && at == self.ops.len()
    }
}

/// Call `f` (open cutoff, setup) for each active Wire Contour operation, without a Vec or a clone.
fn walk_active(world: &World, mut f: impl FnMut(bool, Option<&str>)) {
    world.each_entity::<&crate::schema::Operation>(|_, op| {
        if !op.suppressed && matches!(op.params, OpParams::WireContour(_)) {
            f(is_open_cut(op), op.setup.as_deref());
        }
    });
}

fn hash_post(post: &PostRef, h: &mut DefaultHasher) {
    match post {
        PostRef::Builtin => 0u8.hash(h),
        PostRef::Named(n) => (1u8, n).hash(h),
        PostRef::File(p) => (2u8, p).hash(h),
    }
}

fn hash_options(options: &PostScriptOptions, h: &mut DefaultHasher) {
    for (post, map) in &options.by_post {
        post.hash(h);
        for (key, value) in map {
            key.hash(h);
            match value {
                OptionValue::Bool(b) => (0u8, b).hash(h),
                OptionValue::Int(i) => (1u8, i).hash(h),
                OptionValue::Float(x) => (2u8, x.to_bits()).hash(h),
                OptionValue::Str(t) => (3u8, t).hash(h),
            }
        }
    }
}

/// A fingerprint of every post choice and stored script option that [`separation_gap`] can resolve
/// through: the document's, and each setup's (name, order, own post, own script options). The setups
/// are combined without regard to the walk order.
fn post_state(world: &World) -> u64 {
    let mut h = DefaultHasher::new();
    let _ = world.try_get::<&PostRef>(|p| hash_post(p, &mut h));
    let _ = world.try_get::<&PostScriptOptions>(|o| hash_options(o, &mut h));
    let mut setups = 0u64;
    world.each_entity::<(&crate::schema::Name, &SetupDef)>(|_, (name, def)| {
        let mut one = DefaultHasher::new();
        (&name.0, def.order).hash(&mut one);
        def.post.is_some().hash(&mut one);
        if let Some(p) = &def.post {
            hash_post(p, &mut one);
        }
        def.post_properties.is_some().hash(&mut one);
        if let Some(o) = &def.post_properties {
            hash_options(o, &mut one);
        }
        setups = setups.wrapping_add(one.finish());
    });
    setups.hash(&mut h);
    h.finish()
}

/// Read the inputs of the check (owned). Run it when [`SeparationInputs::same_as`] says no.
#[must_use]
pub fn separation_inputs(world: &World) -> SeparationInputs {
    let mut ops = Vec::new();
    walk_active(world, |open, setup| ops.push(OpInput { open, setup: setup.map(str::to_owned) }));
    SeparationInputs { ops, post_state: post_state(world) }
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
    let first = inputs.ops.first()?;
    let setup = first.setup.as_deref();
    let post = posting::post_of_setup(world, setup);
    if !is_native(&post) {
        return None;
    }
    let options = posting::program_options_for_script(world, posting::builtin_post_text(POST).ok()?, Some(&post), setup, None).ok()?;
    let have = options.get("separationLengthMm")?.as_f64()?;
    // A lone open cutoff needs zero; everything else (a punch, a die, a group) is closed.
    let open = matches!(inputs.ops.as_slice(), [op] if op.open);
    let cause = camcraft_post::agie::separation::check(open, have).err()?;
    Some(SeparationGap { setup: setup.unwrap_or_default().to_owned(), cause })
}
