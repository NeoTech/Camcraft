//! The scoped salt of #10074. On a part that is not a shape of revolution, the
//! ring of a Rotary Contour past a free end is now read where the ball meets the
//! part, not where it only touches the end. A cache made before can hold a ring
//! cut into pieces, with a start that the last digit of the mesh chose, so it
//! reads Stale once and cannot post. Whether the part is a shape of revolution
//! is known only after a read of the whole model, so each Rotary Contour is
//! salted. Each other kind keeps its stamp.
//!
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #10002
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the salt into `h` for a Rotary Contour.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && matches!(params, OpParams::RotaryContour { .. }) {
        h.write(b"rotary-contour-end-ring-10074");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_END_RING_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_END_RING_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn a_rotary_contour_reads_stale_and_each_other_kind_does_not() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let ball = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, "BN6", ball).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
        let salted = |kind: OpType| {
            let params = seed_params(kind.ordinal());
            let stamp = |before: bool| {
                SKIP_END_RING_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, "BN6", &SrcRef::Stock, &params, "Op", None).expect("digest");
                SKIP_END_RING_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        assert!(salted(OpType::RotaryContour), "stale");
        for kind in [OpType::RotaryParallel, OpType::RotaryOffset, OpType::RotaryFlow, OpType::RotaryGuided, OpType::MultiAxisContour, OpType::Pocket] {
            assert!(!salted(kind), "{kind:?}: kept");
        }
    }
}
