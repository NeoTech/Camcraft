//! The scoped salt of #10284: with a stock to leave of 0, the 3D level
//! ladder (`Pocket3D`, `MultiAxisRough`) gives a flat floor under the first
//! plane a level of its own. A cache made before can hold a path that keeps
//! up to one stepdown of stock on such a floor, so it reads `Stale` once. An
//! op with a stock to leave, or whose one step reaches from Top to Bottom of
//! Part (no floor lies under a first plane there), keeps its stamp, and so
//! does the rotary wrap, whose ladder finds no flat floor. The model is not
//! read here: a part with no such floor reads `Stale` once too, and its new
//! path is the old one. A stamp is made at each status, and the search of all
//! facets is not for that.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #9407 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Whether this op's ladder can have a floor under its first plane.
fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    let step = match params {
        // The rest pass walks half the step.
        OpParams::Pocket3D { stock_to_leave, stepdown, rest_rough, .. } if *stock_to_leave <= 0.0 => stepdown * if *rest_rough { 0.5 } else { 1.0 },
        OpParams::MultiAxisRough { stock_to_leave, stepdown, .. } if *stock_to_leave <= 0.0 => *stepdown,
        _ => return false,
    };
    // Heights that do not resolve here cannot clear the op: it is salted.
    match super::resolve_params(world, setup, Some(src), params).map(|h| (h.top, h.bottom)) {
        Ok((Some(top), Some(bottom))) => top - bottom > step,
        _ => true,
    }
}

/// Write the #10284 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, setup, src, params) {
        h.write(b"ladder-deep-flat-floors-10284");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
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

    const TOOL: &str = "BN-0600";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    /// The seed of `kind` on the 10 mm cube, with these three numbers.
    fn op(kind: OpType, leave: f64, step: f64, rest: bool) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        match &mut p {
            OpParams::Pocket3D { stock_to_leave, stepdown, rest_rough, .. } => (*stock_to_leave, *stepdown, *rest_rough) = (leave, step, rest),
            OpParams::MultiAxisRough { stock_to_leave, stepdown, .. } | OpParams::RotaryOffset { stock_to_leave, stepdown, .. } => {
                (*stock_to_leave, *stepdown) = (leave, step);
            }
            _ => {}
        }
        p
    }

    fn stamps(world: &flecs_ecs::prelude::World, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_SALT.with(|c| c.set(before));
            let s = current_stamp(world, TOOL, &part, p, "Op", None).expect("digest").0;
            SKIP_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn only_a_ladder_with_no_leave_and_more_than_one_step_moves_its_stamp() {
        let (world, _) = world();
        for (kind, leave, step, rest, moves) in [
            (OpType::Pocket3D, 0.0, 3.0, false, true),
            (OpType::Pocket3D, 0.0, 9.9, false, true),
            (OpType::Pocket3D, 0.0, 10.0, false, false),
            (OpType::Pocket3D, 0.0, 10.0, true, true),
            (OpType::Pocket3D, 0.0, 20.0, true, false),
            (OpType::Pocket3D, 0.01, 3.0, false, false),
            (OpType::MultiAxisRough, 0.0, 3.0, false, true),
            (OpType::MultiAxisRough, 0.0, 10.0, false, false),
            (OpType::MultiAxisRough, 0.3, 3.0, false, false),
            (OpType::RotaryOffset, 0.0, 3.0, false, false),
            (OpType::Pocket, 0.0, 3.0, false, false),
        ] {
            let (now, old) = stamps(&world, &op(kind, leave, step, rest));
            assert_eq!(now != old, moves, "{kind:?} leave {leave} step {step} rest {rest}");
        }
    }

    #[test]
    fn a_saved_pocket3d_cache_with_no_leave_reads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let params = op(OpType::Pocket3D, 0.0, 3.0, false);
        h.execute(&world, CreateOperation::new(&world, "P3D", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P3D").expect("generate"));
        let e = crate::model::find_by_name(&world, "P3D").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("stamp").0;
        SKIP_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "P3D", op.setup.as_deref()).expect("old").0;
        SKIP_SALT.with(|c| c.set(false));
        assert_ne!(current, old);

        let path = std::env::temp_dir().join(format!("camcraft-10284-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1);
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "P3D").expect("op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale must refuse");
        assert!(err.contains("P3D: inputs moved since generation"), "{err}");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_10284::write(world, setup, src, params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
