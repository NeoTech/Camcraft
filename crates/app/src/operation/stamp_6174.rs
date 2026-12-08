//! The scoped salt of #5680 with its #6174 tag: a 3D Pocket that keeps less
//! stock than an operation ahead of it feeds its links through the skin that
//! operation left, and verify judges its rapids against that skin. Since
//! #6174 a downward rapid that ends beside a wall with no feed at its foot
//! is judged too, and fed through the skin. Those caches read Stale once;
//! the scope is the caller's (`thicker_leave_ahead`), so no other stamp moves.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

#[cfg(test)]
thread_local! {
    /// Test seam (#6174): digest as a document saved before the tag did.
    static SKIP_TAG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_tag() -> bool {
    SKIP_TAG.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_tag() -> bool {
    false
}

/// Write the skin-lift salt (#5680) and the downward-skin tag (#6174).
pub(super) fn skin_lift(h: &mut std::hash::DefaultHasher) {
    h.write(b"pocket3d-skin-lift-5680");
    if !skip_tag() {
        h.write(b"downward-skin-6174");
    }
}

/// `f()` with the #6174 tag left out: the stamp a project saved after #5680
/// and before #6174 carries.
#[cfg(test)]
pub(super) fn without_tag<T>(f: impl FnOnce() -> T) -> T {
    SKIP_TAG.with(|c| c.set(true));
    let out = f();
    SKIP_TAG.with(|c| c.set(false));
    out
}
