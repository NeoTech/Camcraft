//! The scoped salt of #10236: a 3D Pocket or a Multi-Axis Rough carries the
//! stock over its Top also where a pass start would feed straight down into
//! it, not only where a rapid enters it. A cache made before can hold that
//! plunge with a clean verdict, so it reads Stale once where the part or the
//! stock can stand over Top Z. A top that nothing can read is salted. An
//! operation whose Top is at or over both tops, and each other kind, keeps
//! its stamp.
//!
//! Provenance: our own staleness design (`stamp`, the `#3704` law, the
//! `#9360` / `#10002` pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Whether #10236 can change this operation's path. The top is the one that
/// #8959 reads (the higher of the part and each stock of the setup): never
/// lower than the stock that the generator carries.
pub(super) fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if !matches!(params, OpParams::Pocket3D { .. } | OpParams::MultiAxisRough { .. }) {
        return false;
    }
    let top_z = super::resolve_params(world, setup, Some(src), params).ok().and_then(|h| h.top);
    let Some(top_z) = top_z.filter(|z| z.is_finite()) else {
        return true;
    };
    super::stamp_8959::judged_top(world, setup, src).is_none_or(|top| top > top_z + 1e-6)
}

/// Write the #10236 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    if !skip_salt() && applies(world, setup, src, params) {
        h.write(b"pocket3d-stock-ceiling-reentry-10236");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#10236): digest as a document saved before the salt did.
    static SKIP_10236: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_10236.with(std::cell::Cell::get)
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
    use crate::operation::{Height, HeightReference, OpStatus, OpType, current_stamp, seed_params, status_of};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn a_pocket3d_op_cache_reads_stale_under_the_10236_law() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let tool = |id: &str| {
            crate::tools::catalog().into_iter().find(|(n, _)| *n == id).map(|(_, t)| t).expect("catalog tool")
        };
        h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool("EM-1000-4FL")).expect("flat"));
        h.execute(&world, AddTool::new(&world, "BN-0600", tool("BN-0600")).expect("ball"));
        h.execute(
            &world,
            SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, Location::default())
                .expect("stock"),
        );
        let mut salted = |name: &str, tool_name: &str, params: &OpParams| {
            h.execute(
                &world,
                CreateOperation::new(&world, name, tool_name, SrcRef::Stock, params.clone()).expect("op"),
            );
            let stamp = |skip: bool| {
                SKIP_10236.with(|c| c.set(skip));
                let s = current_stamp(&world, tool_name, &SrcRef::Stock, params, name, None).expect("digest");
                SKIP_10236.with(|c| c.set(false));
                s
            };
            stamp(false) != stamp(true)
        };
        let mut p3d_under = seed_params(OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { top_z, bottom_z, .. } = &mut p3d_under {
            *top_z = Height::fixed(28.5);
            *bottom_z = Height::fixed(20.0);
        }
        assert!(salted("P3D-Under", "EM-1000-4FL", &p3d_under));

        let mut p3d_flush = seed_params(OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { top_z, bottom_z, .. } = &mut p3d_flush {
            *top_z = Height::of(HeightReference::TopOfStock, 0.0);
            *bottom_z = Height::fixed(20.0);
        }
        assert!(!salted("P3D-Flush", "EM-1000-4FL", &p3d_flush));

        let mut mar_under = seed_params(OpType::MultiAxisRough.ordinal());
        if let OpParams::MultiAxisRough { top_z, bottom_z, .. } = &mut mar_under {
            *top_z = Height::fixed(28.5);
            *bottom_z = Height::fixed(20.0);
        }
        assert!(salted("MAR-Under", "BN-0600", &mar_under));

        assert!(!salted("P2D", "EM-1000-4FL", &seed_params(OpType::Pocket.ordinal())));
        assert!(!salted("ROff", "BN-0600", &seed_params(OpType::RotaryOffset.ordinal())));
    }

    #[test]
    fn a_saved_pocket3d_cache_reads_stale_and_refuses_to_post() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 28.5))));
        h.execute(
            &world,
            SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, Location::default())
                .expect("stock"),
        );
        let em = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, "EM-1000-4FL", em).expect("flat"));

        let mut params = seed_params(OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { clearance_z, top_z, bottom_z, stepdown, .. } = &mut params {
            *clearance_z = Height::fixed(40.0);
            *top_z = Height::fixed(28.5);
            *bottom_z = Height::fixed(20.0);
            *stepdown = 3.0;
        }
        h.execute(&world, CreateOperation::new(&world, "P3D", "EM-1000-4FL", SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P3D").expect("gen"));
        let e = crate::model::find_by_name(&world, "P3D").expect("op");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("stamp").0;

        SKIP_10236.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "P3D", op.setup.as_deref()).expect("old").0;
        SKIP_10236.with(|c| c.set(false));
        assert_ne!(current, old);

        let path = std::env::temp_dir().join(format!("camcraft-10236-pre-salt-{}.camproj", std::process::id()));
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

        History::default().execute(&back, GenerateOperation::new(&back, "P3D").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("regenerated job posts");
    }

    /// The part, or a top that nothing can read, can stand over Top Z where
    /// the declared stock does not.
    #[test]
    fn a_part_over_its_stock_and_an_unknown_top_read_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 7.7))));
        let part = SrcRef::Entity("part".into());
        let at = |top: f64| {
            let mut p = seed_params(OpType::Pocket3D.ordinal());
            if let OpParams::Pocket3D { clearance_z, retract_z, top_z, bottom_z, .. } = &mut p {
                (*clearance_z, *retract_z) = (Height::fixed(60.0), None);
                (*top_z, *bottom_z) = (Height::fixed(top), Height::fixed(4.0));
            }
            p
        };
        assert!(applies(&world, None, &part, &at(6.0)), "no stock: the part stands over Top");
        assert!(!applies(&world, None, &part, &at(7.7)), "no stock: Top at the part top");
        let low = StockShape::Box { dx: 60.0, dy: 60.0, dz: 6.0 };
        h.execute(&world, SetStock::new(&world, low, Location::default()).expect("stock"));
        assert!(applies(&world, None, &part, &at(6.0)), "the part stands over its stock");
        assert!(!applies(&world, None, &part, &at(7.7)), "Top at the higher of the two");
        assert!(applies(&world, None, &SrcRef::Entity("gone".into()), &at(50.0)), "a source with no known top");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        let call = "super::stamp_10236::write(world, setup, src, params, &mut h)";
        assert!(src.lines().any(|l| l.trim_start().starts_with(call)), "stamp_full must call the scoped salt");
    }
}
