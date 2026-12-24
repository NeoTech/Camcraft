//! The scoped salt of #8355: level ground that a mesh file's 32-bit numbers
//! put a hair under Bottom Z is cut at Bottom Z now, where the pass left it
//! without a word, and level ground deeper than that inside the tolerance is
//! a lost-coverage note. A cache made before can hold the path with the
//! floor missing, so it reads Stale once. Every kind that grounds its
//! passes on that support law is salted: a 3D Finish (but not Waterline,
//! whose rings ask no ground), 5-Axis Parallel, 5-Axis Flow, both Swarfs
//! and Rotary Parallel. Whether a model has such a floor is known only from
//! its facets, which a stamp does not read. Every other kind keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7498 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::finishing3d::FinishPattern;

/// Whether this op's passes ask the support law for their ground.
fn applies(params: &OpParams) -> bool {
    match params {
        OpParams::Finish3D { pattern, .. } => *pattern != FinishPattern::Waterline,
        OpParams::Parallel5D { .. }
        | OpParams::Flow5D { .. }
        | OpParams::Swarf { .. }
        | OpParams::AdvancedSwarf { .. }
        | OpParams::RotaryParallel { .. } => true,
        _ => false,
    }
}

/// Write the #8355 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"floor-at-bottom-z-8355");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_FLOOR_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_FLOOR_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    #[test]
    fn a_cache_grounded_before_8355_reads_stale_and_no_other() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let moved = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_FLOOR_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, "BN-0600", &part, p, "Op", None).expect("digest");
                SKIP_FLOOR_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let finish = |to: FinishPattern| {
            let mut p = seed_params(OpType::Finish3D.ordinal());
            let OpParams::Finish3D { pattern, .. } = &mut p else { panic!("a 3D Finish") };
            *pattern = to;
            p
        };
        for to in [FinishPattern::Parallel, FinishPattern::Flat, FinishPattern::Pencil, FinishPattern::Geodesic] {
            assert!(moved(&finish(to)), "{to:?}: stale");
        }
        assert!(!moved(&finish(FinishPattern::Waterline)), "rings ask no ground: kept");
        for kind in [OpType::Parallel5D, OpType::Flow5D, OpType::Swarf, OpType::AdvancedSwarf, OpType::RotaryParallel] {
            assert!(moved(&seed_params(kind.ordinal())), "{kind:?}: stale");
        }
        for kind in [OpType::Pocket3D, OpType::Pocket, OpType::MultiAxisContour, OpType::RotaryContour, OpType::Deburr] {
            assert!(!moved(&seed_params(kind.ordinal())), "{kind:?}: kept");
        }
    }
}
