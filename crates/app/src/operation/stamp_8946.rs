//! The scoped salt of #8946. The links of the 2D Pocket family cross over
//! carried stock that stands over the retract plane, and the dive after a
//! link keeps its plunge height over that stock. A cache made before can
//! hold the rapid through the stock, or the rapid that stops on it, under
//! `OpStatus::Ok`: it reads Stale once and cannot post.
//!
//! Scope, read from the code. A path changes only where the generator has
//! a carried top over the op's retract plane (`Motion::over_carried`,
//! `start_plane::carried_hop`). So the salt is for an op that
//! - is of a kind whose links or dives read that top: 2D Pocket, 2D
//!   Adaptive, 2D Offset, Circular, and a 2D Contour whose dive stops at an
//!   Auto plunge height over zero (its traverses rose with #8810; only the
//!   height of the rapid stop is new);
//! - is upright (`LevelStock::carried` reads no tilted frame);
//! - has a retract plane under the highest material that the setup can
//!   have ([`super::stamp_8959::judged_top`], at or over each carried top).
//!
//! An op with no known height or top is salted. Every other op, and every
//! other kind, keeps its stamp: with no stock over the retract plane its
//! path does not change. A Slot and a Bore run the same ladder, but never
//! with a carried top; a 3D Pocket has its own.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8810
//! and #8959 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::links::FeedStart;

/// Whether the links or the dives of this kind read the carried top.
fn reads_carried_top(params: &OpParams) -> bool {
    match params {
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. } | OpParams::Circular { .. } => true,
        OpParams::Contour { links, .. } => links.approach.plunge_height > 0.0 && links.approach.feed_start == FeedStart::Auto,
        _ => false,
    }
}

/// Whether #8946 can change the path of this op.
fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if !reads_carried_top(params) || params.tilt().is_some() {
        return false;
    }
    let Ok(heights) = super::resolve_params(world, setup, Some(src), params) else {
        return true;
    };
    // No retract plane: the links are on the clearance plane, as before.
    let Some(retract) = heights.retract else {
        return false;
    };
    super::stamp_8959::judged_top(world, setup, src).is_none_or(|top| top > retract.min(heights.clearance))
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, setup, src, params) {
        h.write(b"links-over-carried-stock-8946");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_CARRIED_LINK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_CARRIED_LINK_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_8946_tests.rs"]
mod tests;
