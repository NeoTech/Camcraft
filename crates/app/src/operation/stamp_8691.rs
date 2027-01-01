//! The scoped salt of #8691: the refusal note of an Adaptive plan that is too much work
//! (`budget::too_long`) reads in other words now. A cache made before keeps the old note
//! ("the band round a part?") and reads Stale once, for a 2D Adaptive, and for a 3D Pocket,
//! Multi-Axis Rough or Rotary Offset under the Adaptive strategy (Multi-Axis Rough plans its
//! levels through the 3D Pocket ladder, `multiaxis_rough_prev` -> `pocket3d_prev`). Every other kind and strategy keeps its stamp; an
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
        OpParams::Pocket3D { strategy, .. }
        | OpParams::MultiAxisRough { strategy, .. }
        | OpParams::RotaryOffset { strategy, .. } => matches!(strategy, PocketStrategy::Adaptive),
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
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;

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
        if let OpParams::Pocket3D { strategy, .. }
        | OpParams::MultiAxisRough { strategy, .. }
        | OpParams::RotaryOffset { strategy, .. } = &mut p
        {
            *strategy = how;
        }
        p
    }

    #[test]
    fn an_adaptive_cache_saved_before_8691_reads_stale_and_no_other() {
        assert!(changes(&seed_params(OpType::Adaptive2D.ordinal())), "2D Adaptive: stale");
        for kind in [OpType::Pocket3D, OpType::MultiAxisRough, OpType::RotaryOffset] {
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

    #[test]
    fn a_cache_saved_before_the_salt_reads_stale_after_load_and_does_not_post() {
        // Save, put the pre-salt stamp in the file, load: the 2D Adaptive
        // cache reads Stale once, and the post refuses it until the op is
        // generated again (the #8692 roundtrip, for this salt).
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-1000-4FL", t).expect("tool"));
        let params = seed_params(OpType::Adaptive2D.ordinal());
        let src = SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "A1", "EM-1000-4FL", src, params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "A1").expect("generate"));
        let e = crate::model::find_by_name(&world, "A1").expect("A1");
        let op = crate::model::operation_of(&world, &e).expect("operation");
        let read = |before: bool| {
            SKIP_ADAPTIVE_NOTE_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, &op.tool, &op.src, &op.params, "A1", op.setup.as_deref()).expect("stamp").0;
            SKIP_ADAPTIVE_NOTE_SALT.with(|c| c.set(false));
            s
        };
        let (now, before) = (read(false), read(true));
        assert_ne!(now, before, "the salt moves the 2D Adaptive stamp");
        let path = std::env::temp_dir().join(format!("camcraft-8691-{}.camproj", std::process::id()));
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let stamp = format!("\"stamp\": {now}");
        assert_eq!(text.matches(&stamp).count(), 1, "the file holds the stamp one time");
        let status = |text: &str| {
            std::fs::write(&path, text).expect("write");
            let back = crate::world::new_world();
            crate::project::load(&back, &path).expect("load");
            let e = crate::model::find_by_name(&back, "A1").expect("A1");
            (status_of(&back, &e), back)
        };
        assert_ne!(status(&text).0, OpStatus::Stale, "control: a cache of this build is current");
        let (old, back) = status(&text.replace(&stamp, &format!("\"stamp\": {before}")));
        let _ = std::fs::remove_file(&path);
        assert_eq!(old, OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale path does not post");
        assert!(err.contains("A1: inputs moved since generation"), "{err}");
    }
}
