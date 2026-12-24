//! The scoped salt of #8648: a tabbed 2D Contour now lifts traverses after a
//! dropped tabbed-level lead or a tabbed window-to-window hop above carried
//! stock (`material_top + plunge_height`, capped at `clearance_z`) while
//! keeping `Clearance`, `Auto` and `KeepDown` level links at clearance. A cache
//! made before can hold a rapid through carried stock (or a lowered traverse)
//! under `OpStatus::Ok`, so it reads `Stale` once and refuses to post until
//! regenerated; a 2D Contour without tabs and every other kind keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8369 / #8267 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op is a 2D Contour with tabs.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { tab_count, .. } if *tab_count > 0)
}

/// Write the #8648 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-tabbed-carried-traverse-8648");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8648): digest as a document saved before the salt did.
    static SKIP_TABBED_CARRIED_TRAVERSE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_TABBED_CARRIED_TRAVERSE_SALT.with(std::cell::Cell::get)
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
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn contour(tabs: u32) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { tab_count, .. } = &mut p {
            *tab_count = tabs;
        }
        p
    }

    #[test]
    fn only_tabbed_contours_move_8648_stamp() {
        let (world, _) = world();
        let part = SrcRef::Entity("part".into());
        let stamp = |p: &OpParams, before: bool| {
            SKIP_TABBED_CARRIED_TRAVERSE_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest");
            SKIP_TABBED_CARRIED_TRAVERSE_SALT.with(|c| c.set(false));
            s
        };
        let tabbed = contour(2);
        assert!(applies(&tabbed));
        assert_ne!(stamp(&tabbed, true), stamp(&tabbed, false), "tabbed contour must read stale");

        let untabbed = contour(0);
        assert!(!applies(&untabbed));
        assert_eq!(stamp(&untabbed, true), stamp(&untabbed, false), "untabbed contour keeps its stamp");

        for kind in [OpType::Pocket, OpType::Face] {
            let p = seed_params(kind.ordinal());
            assert_eq!(stamp(&p, true), stamp(&p, false), "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn a_tabbed_contour_cache_saved_before_8648_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let params = contour(2);
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_TABBED_CARRIED_TRAVERSE_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0;
        SKIP_TABBED_CARRIED_TRAVERSE_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #8648 salt must change the tabbed Contour stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8648-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#8648 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "saved pre-#8648 tabbed Contour must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale Contour cache must refuse to post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("regenerated Contour posts");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8648::write(params, &mut h)"), "stamp_full must call the #8648 salt");
    }
}
