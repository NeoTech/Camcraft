//! The scoped salt of #10393: a 3D ladder operation (`Pocket3D`,
//! `MultiAxisRough`, or `RotaryOffset`) with a tool that is not
//! centre-cutting now requires the full tool disc clear at a pass start
//! inside a level instead of permitting a plunge over a cleared core only.
//! A cache made before reads `Stale` once and cannot post an old rim plunge.
//! Centre-cutting tools and all other operation kinds keep their stamp.
//!
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #10184
//! and #10189 patterns); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Whether this op runs the 3D ladder with a tool that is not centre-cutting.
pub(super) fn applies(world: &World, tool_name: &str, params: &OpParams) -> bool {
    let ladder = matches!(params, OpParams::Pocket3D { .. } | OpParams::MultiAxisRough { .. } | OpParams::RotaryOffset { .. });
    ladder && model::find_by_name(world, tool_name).and_then(|e| model::tool_of(world, &e)).is_some_and(|t| !t.center_cutting)
}

/// Write the #10393 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(world, tool_name, params) && !skip_salt() {
        h.write(b"noncc-full-disc-reentry-10393");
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
    use crate::commands::{AddTool, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const CC_TOOL: &str = "EM-0600-4FL";
    const NON_CC_TOOL: &str = "EM-0600-4FL-NONCC";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let cc = catalog().into_iter().find(|(n, _)| *n == CC_TOOL).map(|(_, t)| t).expect("end mill");
        let mut non_cc = cc.clone();
        non_cc.center_cutting = false;
        h.execute(&world, AddTool::new(&world, CC_TOOL, cc).expect("cc tool"));
        h.execute(&world, AddTool::new(&world, NON_CC_TOOL, non_cc).expect("non-cc tool"));
        (world, h)
    }

    fn stamps(world: &flecs_ecs::prelude::World, tool: &str, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_SALT.with(|c| c.set(before));
            let s = current_stamp(world, tool, &part, p, "Op", None).expect("digest").0;
            SKIP_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn only_non_centre_cutting_3d_ladder_ops_move_their_stamp() {
        let (world, _) = world();
        for (kind, tool, moves) in [
            (OpType::Pocket3D, NON_CC_TOOL, true),
            (OpType::MultiAxisRough, NON_CC_TOOL, true),
            (OpType::RotaryOffset, NON_CC_TOOL, true),
            (OpType::Pocket3D, CC_TOOL, false),
            (OpType::MultiAxisRough, CC_TOOL, false),
            (OpType::RotaryOffset, CC_TOOL, false),
            (OpType::Pocket, NON_CC_TOOL, false),
        ] {
            let p = seed_params(kind.ordinal());
            assert_eq!(applies(&world, tool, &p), moves, "{kind:?} {tool}");
            let (now, old) = stamps(&world, tool, &p);
            assert_eq!(now != old, moves, "{kind:?} {tool}");
        }
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_10393::write(world, tool_name, params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
