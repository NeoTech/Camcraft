//! #6123: does an operation hold the post with its own findings, and the
//! status word that says so. One predicate for MCP, the job scripts and
//! the app's operation rows. Provenance: this repo's own Prime Directive
//! ("a result that a check finds unsafe must never read as ok") and the
//! post's per-op law in `posting.rs` (`stream_records`, `review_problems`);
//! no vendor material.
//!
//! The generation status (`OpStatus`) says whether the path is current
//! with its inputs. It does not say whether the post takes it. The post
//! refuses an operation in the program (not suppressed) when one of its
//! live warnings blocks the post (a gouge, a fixture hit, a rapid into
//! the part), or while it carries `needs_review` notes. Such a current
//! operation reads "unsafe" or "needs_review", never "ok".

use super::OpStatus;
use crate::model;
use flecs_ecs::prelude::{Entity, World};

/// What one operation brings to the post: its live warnings (the cached
/// ones plus the first-traverse recheck, as verify and the post read
/// them), the ones that block the post, and its review notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PostHold {
    pub warnings: usize,
    pub blocking: usize,
    pub review: usize,
    pub suppressed: bool,
}

impl PostHold {
    /// The post refuses this operation for its own findings.
    #[must_use]
    pub fn holds(&self) -> bool {
        !self.suppressed && (self.blocking > 0 || self.review > 0)
    }
}

/// Read the hold of one operation from the world.
#[must_use]
pub fn post_hold(world: &World, entity: &Entity) -> PostHold {
    let warns = super::first_traverse_entity_warnings(world, entity);
    PostHold {
        warnings: warns.len(),
        blocking: warns.iter().filter(|w| w.blocks_post()).count(),
        review: model::operation_meta_of(world, entity).needs_review.len(),
        suppressed: model::operation_of(world, entity).is_some_and(|op| op.suppressed),
    }
}

/// The status word of an operation row: the generation status, except
/// that a current path the post refuses reads "unsafe" (a blocking
/// warning) or "needs_review" (review notes only).
#[must_use]
pub fn status_word(status: OpStatus, hold: &PostHold) -> &'static str {
    match status {
        OpStatus::Ok if hold.holds() && hold.blocking > 0 => "unsafe",
        OpStatus::Ok if hold.holds() => "needs_review",
        OpStatus::Ok => "ok",
        OpStatus::Stale => "stale",
        OpStatus::Never => "never",
        OpStatus::Failed => "failed",
    }
}
