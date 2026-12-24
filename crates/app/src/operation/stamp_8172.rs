//! The scoped salt of #8172: an operation whose wall allowance is
//! negative (an undersize, `stock_to_leave_of(params) < 0`). For it the
//! verify solid law now judges the cutting edge capped at `r - u` (a dive
//! into a floor under an undersize wall convicts), a value within the
//! tolerance of the tool radius is refused, a 2D Contour on a model source
//! keeps its floors at 0 and refuses to cut a wall it did not pick. A
//! drawn-chain Contour at a negative stock could be saved with `OpStatus::Ok`
//! under main's law, so such caches read `Stale` once and refuse to post
//! until regenerated. Every operation at a stock of 0 or more keeps its
//! stamp: none of those laws reads anything there.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7026 / #7498 / #8267 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether this op leaves a negative wall allowance.
pub(super) fn applies(params: &OpParams) -> bool {
    super::stock_to_leave_of(params) < 0.0
}

/// Write the #8172 salt into `h` where [`applies`] holds.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"undersize-wall-capped-edge-8172");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8172): digest as a document saved before the salt did.
    static SKIP_UNDERSIZE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_UNDERSIZE_SALT.with(std::cell::Cell::get)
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
    use crate::operation::{Height, HeightReference, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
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

    fn contour(leave: f64) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut p {
            *stock_to_leave = leave;
            *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
            *retract_z = Height::of(HeightReference::TopOfStock, 5.0);
            *top_z = Height::fixed(20.0);
            *bottom_z = Height::fixed(8.0);
            *stepdown = 4.0;
        }
        p
    }

    fn stamp(world: &flecs_ecs::prelude::World, p: &OpParams, before: bool) -> u64 {
        SKIP_UNDERSIZE_SALT.with(|c| c.set(before));
        let s = current_stamp(world, TOOL, &SrcRef::Entity("part".into()), p, "C", None).expect("digest").0;
        SKIP_UNDERSIZE_SALT.with(|c| c.set(false));
        s
    }

    #[test]
    fn only_a_negative_wall_allowance_moves_its_stamp() {
        let (world, _) = world();
        for leave in [-0.05, -0.5, -4.5] {
            let p = contour(leave);
            assert!(applies(&p), "{leave} is an undersize");
            assert_ne!(stamp(&world, &p, true), stamp(&world, &p, false), "{leave} must read stale");
        }
        for leave in [0.0, 0.05, 0.5] {
            let p = contour(leave);
            assert!(!applies(&p), "{leave} is not an undersize");
            assert_eq!(stamp(&world, &p, true), stamp(&world, &p, false), "{leave} keeps its stamp");
        }
        for kind in [OpType::Pocket, OpType::Face, OpType::Contour] {
            let p = seed_params(kind.ordinal());
            assert_eq!(stamp(&world, &p, true), stamp(&world, &p, false), "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn an_undersize_cache_saved_before_8172_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), contour(-0.05)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        assert_eq!(status_of(&world, &e), OpStatus::Ok, "the undersize contour generates");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_UNDERSIZE_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0;
        SKIP_UNDERSIZE_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #8172 salt must change the stamp");

        let path = std::env::temp_dir().join(format!("camcraft-8172-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#8172 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "a saved pre-#8172 undersize cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale undersize cache must refuse to post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("the regenerated undersize contour posts");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8172::write(params, &mut h)"), "stamp_full must call the #8172 salt");
    }
}
