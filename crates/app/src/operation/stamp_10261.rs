//! The scoped salt of #10261. A leaning first pose at or above the clearance height
//! opens with a zero-length rapid that `withdraws` previously treated as a withdrawal
//! along the tool axis (`h >= 0.0`). Law (d7) now checks zero-length leaning poses
//! against standing stock, so a Multi-Axis Contour cache made before reads Stale
//! once. Other operation kinds keep their stamp.
//!
//! Provenance: our own staleness design (`stamp`, `#3704`, the `#9418` pattern);
//! no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether #10261 can change this operation's verification verdict.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::MultiAxisContour { .. })
}

/// Write the #10261 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"leaning-zero-length-rapid-10261");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt was added.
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
    use crate::operation::{KIND_COUNT, OpType, SrcRef, current_stamp, seed_params};
    use crate::stock::StockShape;

    const TOOL: &str = "BN-0600";

    fn world() -> flecs_ecs::prelude::World {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(
            &world,
            ImportModel::from_mesh(
                "part",
                cube(
                    Point3::new(-20.0, -20.0, 0.0),
                    Point3::new(20.0, 20.0, 25.0),
                ),
            ),
        );
        let stock = StockShape::Box {
            dx: 40.0,
            dy: 40.0,
            dz: 30.0,
        };
        h.execute(
            &world,
            SetStock::new(&world, stock, Default::default()).expect("stock"),
        );
        let tool = crate::tools::catalog()
            .into_iter()
            .find(|(n, _)| *n == TOOL)
            .map(|(_, t)| t)
            .expect("ball");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        world
    }

    fn digest(world: &flecs_ecs::prelude::World, params: &OpParams, before: bool) -> u64 {
        SKIP_SALT.with(|c| c.set(before));
        let s = current_stamp(
            world,
            TOOL,
            &SrcRef::Entity("part".into()),
            params,
            "Contour",
            None,
        )
        .expect("digest")
        .0;
        SKIP_SALT.with(|c| c.set(false));
        s
    }

    #[test]
    fn only_a_multi_axis_contour_moves_its_stamp() {
        let world = world();
        let contour = seed_params(OpType::MultiAxisContour.ordinal());
        assert!(applies(&contour));
        assert_ne!(
            digest(&world, &contour, false),
            digest(&world, &contour, true)
        );
        for kind in (0..KIND_COUNT).filter(|k| *k != OpType::MultiAxisContour.ordinal()) {
            let other = seed_params(kind);
            assert!(!applies(&other));
            assert_eq!(digest(&world, &other, false), digest(&world, &other, true));
        }
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs"),
        )
        .expect("stamp.rs");
        assert!(
            src.contains("stamp_10261::write(params, &mut h)"),
            "stamp_full must call the scoped salt"
        );
    }
}
