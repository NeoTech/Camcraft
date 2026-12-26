//! Whether a tangent arc or line lead (#8079) meets the setup's
//! workholding: the lead's own moves, exactly as the program would post
//! them, handed to the law the post gate runs on the finished program.
//!
//! The kernel holds no steel law of its own. It writes the lead on a
//! trial program that starts where the tool stands, in the pose it holds,
//! with the move that follows it (the pass's first chord after a lead-in,
//! the retract or the exit after a lead-out), and asks the caller's
//! [`LeadSteel`]. A lead that strikes is not written: the pass keeps
//! lead-off's plunge or lift, so its moves there are lead-off's. Rounds 3
//! to 6 of #8652 read windows past the part's ends in its place; each
//! left out a place where steel can stand (over the part's length, beside
//! the pass).
//!
//! Provenance: our own code (#8079); no vendor material consulted.

use crate::cl::Toolpath;

/// The post gate's workholding law, as the caller runs it.
pub trait LeadSteel: Sync + std::fmt::Debug {
    /// Why a move of `path` meets workholding, or `None` where every move
    /// is proved clear. `path` stands in the facets' frame, its tips the
    /// real tool's. What cannot be judged, or what the machine cannot hold,
    /// is a reason, never `None`.
    fn strikes(&self, path: &Toolpath) -> Option<String>;
}
