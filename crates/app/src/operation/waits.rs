//! Whether an operation waits for its picks: a Drill, Bore or Thread whose
//! hole list is empty. The page and Issues say so calmly ("Waiting for
//! picks"); the post still holds the operation, as for a path never made.
//! Provenance: our own design notes; no HSMWorks material involved.

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::machine::Kind;
use crate::schema::Operation;

/// The operation waits for its holes. A lathe drill with no list is no
/// wait: it cuts on the axis of the part.
#[must_use]
pub fn waits_for_picks(world: &World, op: &Operation) -> bool {
    let empty = match &op.params {
        OpParams::Drill { holes, cross, .. } => holes.is_empty() && cross.is_empty(),
        OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes.is_empty(),
        _ => return false,
    };
    empty && crate::setup_mount::kind_of_setup(world, op.setup.as_deref()) != Kind::Lathe
}
