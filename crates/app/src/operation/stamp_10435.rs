//! The scoped salt of #10435: each level of a Rotary Offset goes to the
//! end planes of the model now, where it left a ring of stock before. A
//! cache made before reads Stale once. Each other kind keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #6168
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #10435 salt into `h` for a Rotary Offset.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::RotaryOffset { .. }) {
        h.write(b"rotary-offset-model-ends-10435");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    #[test]
    fn a_rotary_offset_saved_before_10435_reads_stale_and_no_other() {
        let salted = |kind: OpType| {
            let mut h = std::hash::DefaultHasher::new();
            write(&seed_params(kind.ordinal()), &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        assert!(salted(OpType::RotaryOffset), "its path changed");
        for kind in [OpType::Pocket3D, OpType::MultiAxisRough, OpType::RotaryContour, OpType::RotaryParallel, OpType::RotaryFlow, OpType::RotaryGuided] {
            assert!(!salted(kind), "{kind:?} keeps its stamp");
        }
    }
}
