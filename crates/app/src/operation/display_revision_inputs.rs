//! Extra world inputs of display-only operation and post verdicts.
//! Provenance: CamCraft's document and post verification laws.

use flecs_ecs::prelude::*;
use std::sync::{Arc, atomic::AtomicU64};
use super::observe_rev;

/// World writes relevant to operation order, suppression and path presence.
/// Readers also key on the active setup name. Playback can temporarily
/// switch to a different setup every draw without editing any operation.
/// The full display revision still observes those switches for verdicts.
#[must_use]
pub fn path_display_revision(world: &World) -> u64 {
    use flecs_ecs::core::WorldGet;
    use std::sync::atomic::Ordering;
    world
        .try_get::<&crate::schema::FirstTraverseCache>(|cache| cache.path_rev.load(Ordering::Relaxed))
        .unwrap_or_else(|| super::cache_of(world).path_rev.load(Ordering::Relaxed))
}

pub(super) fn observe(world: &World, rev: &Arc<AtomicU64>, paths: &Arc<AtomicU64>) {
    // setup::operation_order reads the named setups and operations, their
    // order and the operation's setup. The program gate also tests Toolpath.
    observe_rev::<crate::schema::Name>(world, paths);
    observe_rev::<crate::schema::SetupDef>(world, paths);
    observe_rev::<crate::schema::Operation>(world, paths);
    observe_rev::<crate::schema::OperationMeta>(world, paths);
    observe_rev::<crate::schema::Toolpath>(world, paths);

    // These records also affect the operation state and the full post verdict.
    // Observe their direct writes, in addition to the UI history's revision.
    observe_rev::<crate::schema::Name>(world, rev);
    observe_rev::<crate::schema::Revision>(world, rev);
    observe_rev::<crate::schema::StockMaterial>(world, rev);
    observe_rev::<crate::schema::ToolBody>(world, rev);
    observe_rev::<crate::schema::ToolCutter>(world, rev);
    observe_rev::<crate::schema::ToolAssembly>(world, rev);
    observe_rev::<crate::schema::DocumentComponents>(world, rev);
    observe_rev::<crate::schema::OperationMeta>(world, rev);
    observe_rev::<crate::schema::GenFailure>(world, rev);
    observe_rev::<crate::schema::ProgramEntry>(world, rev);
    observe_rev::<crate::schema::PatternDef>(world, rev);
    observe_rev::<crate::schema::ModelGroupDef>(world, rev);
    observe_rev::<crate::schema::GeometryDef>(world, rev);
    observe_rev::<crate::schema::Sketch>(world, rev);
    observe_rev::<crate::schema::ReducedFidelity>(world, rev);
    observe_rev::<crate::schema::FidelityVouched>(world, rev);
    observe_rev::<crate::schema::Units>(world, rev);
    observe_rev::<crate::schema::PostOptions>(world, rev);
    observe_rev::<crate::schema::PostScriptOptions>(world, rev);
    observe_rev::<crate::schema::ProgramInfo>(world, rev);
    observe_rev::<crate::schema::DocumentWorkOffset>(world, rev);
    observe_rev::<crate::schema::WorkMaterialDef>(world, rev);
    observe_rev::<crate::modeled_threads::ModeledThreads>(world, rev);
}

#[cfg(test)]
#[path = "display_revision_inputs_tests.rs"]
mod tests;
