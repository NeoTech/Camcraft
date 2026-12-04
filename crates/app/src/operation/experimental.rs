//! The experimental mark of a kernel path (#4879, decision 4882 D3): an
//! operation whose cached path the path kernel planned carries
//! `Warning::KernelExperimental`. That warning holds the post on each
//! route; this module names those operations for the status line.
//! Provenance: our own design record `docs/decisions/4879-kernel-post-hold.md`.

use flecs_ecs::prelude::World;

use crate::model;
use crate::verify::Warning;

/// Whether `warnings` mark a path of the path kernel.
#[must_use]
pub fn is_kernel_experimental(warnings: &[Warning]) -> bool {
    warnings.iter().any(|w| matches!(w, Warning::KernelExperimental { .. }))
}

/// The names of the operations whose cached path the path kernel planned,
/// in document order. Empty when no operation has a kernel path.
#[must_use]
pub fn experimental_ops(world: &World) -> Vec<String> {
    model::named_entities(world)
        .into_iter()
        .filter(|(_, e)| model::is_operation(world, e))
        .filter(|(_, e)| model::with_toolpath(world, e, |t| is_kernel_experimental(&t.warnings)).unwrap_or(false))
        .map(|(name, _)| name)
        .collect()
}
