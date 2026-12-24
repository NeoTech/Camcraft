//! The scoped salt of #8061: the raster of a 3D Finish (and of the 5-axis
//! Parallel that rides it) cuts the floor strips that its march stepped
//! over, so its path can move on unchanged inputs and a cache made before
//! reads Stale once. The patterns with no raster pass, and every other
//! kind, keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7117 / #7342 / #7442 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::finishing3d::FinishPattern;

/// Whether this op's path walks the raster pass (`finishing3d::raster`).
pub(super) fn applies(params: &OpParams) -> bool {
    match params {
        OpParams::Finish3D { pattern, .. } => matches!(
            pattern,
            FinishPattern::Parallel
                | FinishPattern::ParallelMulti
                | FinishPattern::Scallop
                | FinishPattern::SteepShallow
                | FinishPattern::Ramp
                | FinishPattern::Blend
        ),
        OpParams::Parallel5D { .. } => true,
        _ => false,
    }
}

/// Write the #8061 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"raster-floor-strips-8061");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_STRIPS_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_STRIPS_SALT.with(std::cell::Cell::get)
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

    const BALL: &str = "BN-0600";

    #[test]
    fn a_cache_saved_before_8061_reads_stale_for_the_raster_patterns_only() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == BALL).map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, BALL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let moved = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_STRIPS_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, BALL, &part, p, "Op", None).expect("digest");
                SKIP_STRIPS_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let finish = |want: FinishPattern| {
            let mut p = seed_params(OpType::Finish3D.ordinal());
            if let OpParams::Finish3D { pattern, .. } = &mut p {
                *pattern = want;
            }
            p
        };
        use FinishPattern::*;
        for pattern in [Parallel, ParallelMulti, Scallop, SteepShallow, Ramp, Blend] {
            assert!(moved(&finish(pattern)), "{pattern:?} rides the raster: its old cache reads Stale");
        }
        for pattern in [Waterline, Radial, Spiral, Contour, Project, Flat, Flow, Morph] {
            assert!(!moved(&finish(pattern)), "{pattern:?} has no raster pass: its stamp stays");
        }
        assert!(moved(&seed_params(OpType::Parallel5D.ordinal())), "5-Axis Parallel rides the raster");
        assert!(!moved(&seed_params(OpType::Swarf.ordinal())), "Swarf asks for no second look");
        assert!(!moved(&seed_params(OpType::Pocket.ordinal())), "a 2D Pocket keeps its stamp");
    }
}
