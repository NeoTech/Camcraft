//! The stored record of a failed generation (#4480): why the last
//! generation of an operation failed, and the stamp of the inputs that it
//! read. The record applies only while the live inputs still have that
//! stamp, so an edit gives the operation its normal state again. Writing
//! the record also clears the stored success stamp of the old cache, so
//! that cache never reads current again (not after an edit back, not in
//! a reader that ignores the record): only a successful generation, or
//! an undo of the record, gives it a current stamp.
//! Provenance: our own domain model (design note of #4480); no HSMWorks
//! material involved.

use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Component, Entity, World};

use super::GenStamp;

/// Why the last generation of an operation failed. Written only by the
/// `RecordGenerationFailure` command; a successful `GenerateOperation`
/// removes it. The old cache (if any) stays for reference, but the post
/// refuses the operation while the record applies.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct GenFailure {
    /// The stamp of the inputs that the failed run read. Inputs that
    /// cannot be stamped (the stock or the source is gone) get no record.
    pub stamp: GenStamp,
    /// The refusal, in the generator's words.
    pub message: String,
    /// The spot that the refusal names, world coordinates, if any.
    pub at: Option<[f64; 3]>,
    /// The program ahead was not ready (previous-operations rest mode):
    /// the record then applies only while that stays true, so a repair of
    /// the operation ahead ends it, also when it gives the same path.
    pub ahead: bool,
}

/// The failure record of `entity`, if one is stored (applying or not).
#[must_use]
pub fn failure_of(world: &World, entity: &Entity) -> Option<GenFailure> {
    entity.entity_view(world).try_get::<&GenFailure>(Clone::clone)
}
