//! The scoped salt of #6549: a Face rapids to a plunge height over the
//! material before it feeds down, and a stepdown with no Top Z stages from
//! the stock top, so the path moves on unchanged inputs. Only Face caches
//! read Stale once; every other kind keeps its stamp. Provenance: our own
//! staleness design (`stamp`, the #3704 law); no vendor material.

use std::hash::Hasher;

use super::*;

/// Write the #6549 salt into `h` for a Face.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Face { .. }) && !skip_salt() {
        h.write(b"face-feed-height-stage-6549");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#6549): digest as a document saved before the salt did.
    pub(super) static SKIP_FACE_FEED_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_FACE_FEED_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_6549_tests.rs"]
mod face_feed_tests;
