//! The scoped salt of #8946: a 2D rapid down keeps its plunge height over material that stands over the retract plane
//! (`descent_dive::feed_down_over`, `contour_ring_link::ring_dive`, `tab_lift::TabLift`). A cache made before can hold a rapid that ends on the top of
//! that material, so it reads `Stale` once and refuses to post until it is made again. The stamp does not know where the material
//! stands, so each cache in scope reads `Stale` once.
//!
//! Scope, read from the motion code: each 2D kind that can give that dive a material top over its retract plane. A 2D Contour,
//! Pocket, Adaptive, Offset and Circular get a carried top, as in `stamp_8810`. A rings Bore gets the stock over the mouth of a
//! hole (`bore_carried`, #9019). A Trace and an Engrave of a sketch read the top of the job's stock as their material top. No other
//! kind is in scope: a Slot and a Chamfer keep their material top at or under the retract plane, a helical Bore and an edge-follow Trace do
//! not run this dive, and a 3D kind has its own descent.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8810 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::BoreStrategy;

/// Write the #8946 salt into `h` for a kind in its scope.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    use OpParams as P;
    if matches!(
        params,
        P::Contour { .. } | P::Pocket { .. } | P::Offset2D { .. } | P::Adaptive2D { .. } | P::Circular { .. }
            | P::Bore { strategy: BoreStrategy::Rings, .. }
            | P::Trace { edge: None, .. }
            | P::Engrave { .. }
    ) {
        h.write(b"rapid-down-plunge-height-over-carried-8946");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn digest(p: &OpParams) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        write(p, &mut h);
        h.finish()
    }

    fn bore(s: BoreStrategy) -> OpParams {
        let mut p = seed_params(OpType::Bore.ordinal());
        if let OpParams::Bore { strategy, .. } = &mut p {
            *strategy = s;
        }
        p
    }

    #[test]
    fn each_kind_whose_path_can_change_reads_stale_and_no_other_does() {
        let empty = std::hash::DefaultHasher::new().finish();
        for kind in [OpType::Contour, OpType::Pocket, OpType::Offset2D, OpType::Adaptive2D, OpType::Circular, OpType::Trace, OpType::Engrave] {
            assert_ne!(digest(&seed_params(kind.ordinal())), empty, "{kind:?} must read stale");
        }
        assert_ne!(digest(&bore(BoreStrategy::Rings)), empty, "a rings bore must read stale");
        assert_eq!(digest(&bore(BoreStrategy::Helical { spring_pass: false })), empty, "a helical bore keeps its stamp");
        for kind in [OpType::Slot, OpType::Chamfer2D, OpType::Face, OpType::Pocket3D] {
            assert_eq!(digest(&seed_params(kind.ordinal())), empty, "{kind:?} keeps its stamp");
        }
    }
}
