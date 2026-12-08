//! #6123: the status word and warning counts of one operation row, as the
//! scripts and MCP report it. Provenance: this repo's own Prime Directive
//! ("a result that a check finds unsafe must never read as ok"); no
//! vendor material.
//!
//! The generation status (`OpStatus`) says whether the path is current
//! with its inputs. It does not say whether the path is safe. A current
//! path whose own checks find a warning that blocks the post (a gouge, a
//! fixture hit, a rapid into the part) is reported `"unsafe"`, never
//! `"ok"`, with the counts beside it, so that a `generate` reply cannot
//! say "ok" for moves that verify and the post refuse.

use crate::model;
use crate::operation::OpStatus;
use flecs_ecs::prelude::{Entity, World};

/// The live warnings of one operation, counted: all of them, and the
/// ones that block the post (`Warning::blocks_post`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WarningCount {
    pub all: usize,
    pub blocking: usize,
}

/// Count the warnings that `verify` and the post read for this operation
/// (`first_traverse_entity_warnings`: the cached ones plus the live
/// first-traverse recheck).
pub(crate) fn warning_count(world: &World, entity: &Entity) -> WarningCount {
    let warns = crate::operation::first_traverse_entity_warnings(world, entity);
    WarningCount {
        all: warns.len(),
        blocking: warns.iter().filter(|w| w.blocks_post()).count(),
    }
}

/// The status word of an operation row: `st_str` of the generation
/// status, except that a current path of an operation that is in the
/// program (not suppressed) with a blocking warning is `"unsafe"`.
pub(crate) fn status_word(world: &World, entity: &Entity, status: OpStatus, count: WarningCount) -> &'static str {
    let suppressed = model::operation_of(world, entity).is_some_and(|op| op.suppressed);
    if status == OpStatus::Ok && count.blocking > 0 && !suppressed {
        "unsafe"
    } else {
        super::api::st_str(status)
    }
}
