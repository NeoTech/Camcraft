//! Cache salt for #10265: a Slot Undercut beside an upright round stock reads the
//! true circle of `RoundStock`, so entries in the sliver between the 32-gon mesh
//! and the circle invalidate earlier cached paths.
//! Provenance: our own cache-key design; no vendor source consulted.

use std::hash::{Hash, Hasher};

use flecs_ecs::prelude::World;

use crate::operation::OpParams;
use crate::stock::StockShape;

#[cfg(test)]
thread_local! {
    static SKIP_UNDERCUT_ROUND_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Mixes the `#10265` round-stock sliver salt into `h` for `SlotUndercut` ops
/// whose setup holds a `StockShape::Cylinder`.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, params: &OpParams, h: &mut impl Hasher) {
    if !matches!(params, OpParams::SlotUndercut(_)) {
        return;
    }
    let Some(stock) = crate::setup_stock::effective_stock_entity(world, setup) else {
        return;
    };
    if !matches!(crate::model::stock_def_of(world, &stock), Some(StockShape::Cylinder { .. })) {
        return;
    }
    #[cfg(test)]
    if SKIP_UNDERCUT_ROUND_SALT.with(std::cell::Cell::get) {
        return;
    }
    "undercut-round-10265".hash(h);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{SrcRef, current_stamp};
    use crate::schema::Location;
    use crate::tools::{Tool, ToolKind, catalog};

    struct SkipGuard;

    impl Drop for SkipGuard {
        fn drop(&mut self) {
            SKIP_UNDERCUT_ROUND_SALT.with(|flag| flag.set(false));
        }
    }

    fn without_salt<T>(f: impl FnOnce() -> T) -> T {
        SKIP_UNDERCUT_ROUND_SALT.with(|flag| flag.set(true));
        let _guard = SkipGuard;
        f()
    }

    fn catalog_tool(name: &str) -> Tool {
        catalog()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| t)
            .expect("catalog entry")
    }

    fn stamp_for(world: &World, tool: &str, src: &SrcRef, params: &OpParams) -> u64 {
        current_stamp(world, tool, src, params, "Op", None)
            .expect("valid stamp")
            .0
    }

    fn cylinder_world() -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(
            &world,
            ImportModel::from_mesh(
                "part",
                cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, 20.0)),
            ),
        );
        h.execute(
            &world,
            SetStock::new(&world, StockShape::Cylinder { diameter: 100.0, height: 20.0 }, Location::default())
                .expect("cylinder"),
        );
        let tslot = crate::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
        h.execute(&world, AddTool::new(&world, "TS", tslot).expect("tslot"));
        h.execute(&world, AddTool::new(&world, "EM-0800-4FL", catalog_tool("EM-0800-4FL")).expect("mill"));
        world
    }

    #[test]
    fn undercut_round_salt_scopes_to_cylinder_slot_undercut() {
        let world = cylinder_world();
        let under = crate::operation::seed_params(crate::operation::OpType::SlotUndercut.ordinal());
        for src in [SrcRef::Stock, SrcRef::Entity("part".into())] {
            let with = stamp_for(&world, "TS", &src, &under);
            let old = without_salt(|| stamp_for(&world, "TS", &src, &under));
            assert_ne!(with, old, "SlotUndercut on cylinder stock ({src:?}) must move its stamp");
        }
        let slot = crate::operation::seed_params(crate::operation::OpType::Slot.ordinal());
        assert_eq!(
            stamp_for(&world, "EM-0800-4FL", &SrcRef::Stock, &slot),
            without_salt(|| stamp_for(&world, "EM-0800-4FL", &SrcRef::Stock, &slot)),
            "other op kinds must keep their stamp"
        );
        let mut h = History::default();
        h.execute(
            &world,
            SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default())
                .expect("box"),
        );
        assert_eq!(
            stamp_for(&world, "TS", &SrcRef::Stock, &under),
            without_salt(|| stamp_for(&world, "TS", &SrcRef::Stock, &under)),
            "SlotUndercut on box stock must keep its stamp"
        );
    }
}
