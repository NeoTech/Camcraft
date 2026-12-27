//! The scoped salt of #8691: the refusal note of an Adaptive plan that is too much work
//! (`budget::too_long`) reads in other words now. A cache made before keeps the old note
//! ("the band round a part?") and reads Stale once, for a 2D Adaptive, and for a 3D Pocket or
//! Rotary Offset under the Adaptive strategy. Every other kind and strategy keeps its stamp; an
//! Auto op is left out on purpose (the saved catalog projects of #6168 and #4062 hold Auto
//! caches that must keep reading Ok), so it shows the new note when its inputs next change. Provenance: our own staleness design (`stamp`, the #3704 law, the #8136 pattern); no
//! vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::PocketStrategy;

/// Whether this op can plan by the Adaptive growth, and so can refuse with the note.
fn applies(params: &OpParams) -> bool {
    match params {
        OpParams::Adaptive2D { .. } => true,
        OpParams::Pocket3D { strategy, .. } | OpParams::RotaryOffset { strategy, .. } => {
            matches!(strategy, PocketStrategy::Adaptive)
        }
        _ => false,
    }
}

/// Write the #8691 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(params) {
        h.write(b"adaptive-refusal-note-8691");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_ADAPTIVE_NOTE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_ADAPTIVE_NOTE_SALT.with(std::cell::Cell::get)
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

    /// Whether the salt changes the stamp of `p`.
    fn changes(p: &OpParams) -> bool {
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        h.execute(&world, AddTool::new(&world, "EM-0600-4FL", t).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stamp = |before: bool| {
            SKIP_ADAPTIVE_NOTE_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "EM-0600-4FL", &part, p, "Op", None).expect("digest");
            SKIP_ADAPTIVE_NOTE_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    fn pocket3d(kind: OpType, how: PocketStrategy) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Pocket3D { strategy, .. } | OpParams::RotaryOffset { strategy, .. } = &mut p {
            *strategy = how;
        }
        p
    }

    #[test]
    fn an_adaptive_cache_saved_before_8691_reads_stale_and_no_other() {
        assert!(changes(&seed_params(OpType::Adaptive2D.ordinal())), "2D Adaptive: stale");
        for kind in [OpType::Pocket3D, OpType::RotaryOffset] {
            assert!(changes(&pocket3d(kind, PocketStrategy::Adaptive)), "{kind:?}: stale");
            for how in [PocketStrategy::Auto, PocketStrategy::Zigzag, PocketStrategy::Waterline, PocketStrategy::OffsetRings] {
                assert!(!changes(&pocket3d(kind, how)), "{kind:?} {how:?}: kept");
            }
        }
        for kind in [OpType::Pocket, OpType::Contour] {
            assert!(!changes(&seed_params(kind.ordinal())), "{kind:?}: kept");
        }
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8691::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
