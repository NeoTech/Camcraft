//! The arcs that the feeds down at a level keep off while a 3D Pocket is
//! planned a second time (#8650).
//!
//! A ring level walks its passes on arcs fitted within `ARC_FIT_TOL` of
//! the planned points, but the feed from a dive to the pass start is
//! proved against the points. Near a tangent the arc bows past its
//! chords, and the feed can cross it: the `Crossing` that holds the post.
//! Which passes of a level are walked on arcs is known only from the
//! finished path (an engagement limit walks the first one on its points),
//! so the first plan asks nothing here. The app reads the arcs off a path
//! that is held for such a crossing, installs them with
//! [`Scope::install`] and plans the operation again: then a dive spot
//! along the pass and an open side (`along_pass`, `open_side`) are
//! kept only where their feed crosses none of them.
//!
//! The arcs are per thread, as the flag of `cancel.rs`; a level's descents
//! are planned on the thread that runs the job. With no scope nothing is
//! asked and nothing changes.
//!
//! Provenance: our own design; the law is this crate's crossing law for
//! moves not yet posted (`machining2d::seg_crosses_prior`, the orientation
//! predicate of O'Rourke, "Computational Geometry in C").

use std::cell::RefCell;

use crate::cl::Move;
use crate::geo2d::Point2;
use crate::machining2d::seg_crosses_prior;

thread_local! {
    static ARCS: RefCell<Vec<Move>> = const { RefCell::new(Vec::new()) };
}

/// The arcs of this thread while the scope lives. Drop restores the ones
/// that were there before.
#[must_use = "the arcs are uninstalled when the scope drops"]
pub struct Scope {
    prev: Vec<Move>,
}

impl Scope {
    /// Keep the feeds of this thread's next plan off `arcs` (in the frame
    /// that the generator plans in).
    pub fn install(arcs: Vec<Move>) -> Self {
        Self { prev: ARCS.with(|a| a.replace(arcs)) }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let prev = std::mem::take(&mut self.prev);
        ARCS.with(|a| a.replace(prev));
    }
}

/// Does the feed from `d` to `e` on plane `z` cross none of the arcs?
pub(super) fn clears(d: Point2, e: Point2, z: f64) -> bool {
    ARCS.with(|a| {
        let arcs = a.borrow();
        arcs.is_empty() || !seg_crosses_prior(d, e, z, z, &arcs)
    })
}

#[cfg(test)]
#[path = "keep_off_tests.rs"]
mod tests;
