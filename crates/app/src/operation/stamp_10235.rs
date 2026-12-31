//! The scoped salt of #10235: a 3D Pocket with Offset shells fed down between
//! its rings, and inside a ring, at whatever angle the shell asked, into
//! solid at the cutting feed; it now goes down at the ramp angle. A cache
//! made before reads `Stale` once. The option alone reaches that code, so a
//! 3D Pocket without it and each other operation keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9407
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #10235 salt into `h` for a 3D Pocket with Offset shells.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Pocket3D { shell: true, .. }) && !skip_salt() {
        h.write(b"offset-shell-descent-angle-10235");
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

    const TOOL: &str = "EM-1000-4FL";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn pocket(on: bool) -> OpParams {
        let mut p = seed_params(OpType::Pocket3D.ordinal());
        let OpParams::Pocket3D { shell, .. } = &mut p else { panic!("Pocket3D") };
        *shell = on;
        p
    }

    /// The digest that a cache from before #10235 holds.
    fn before<T>(f: impl FnOnce() -> T) -> T {
        SKIP_SALT.set(true);
        let r = f();
        SKIP_SALT.set(false);
        r
    }

    #[test]
    fn only_a_3d_pocket_with_offset_shells_reads_stale() {
        let (world, _) = world();
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = || current_stamp(&world, TOOL, &part, p, "Op", None).expect("digest").0;
            before(digest) != digest()
        };
        assert!(stale(&pocket(true)));
        assert!(!stale(&pocket(false)), "no shell: the path did not change");
        for kind in [OpType::Pocket, OpType::MultiAxisRough, OpType::RotaryOffset] {
            assert!(!stale(&seed_params(kind.ordinal())), "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn a_shell_path_saved_before_10235_reads_stale_and_then_regenerates() {
        let (world, mut h) = world();
        before(|| {
            h.execute(&world, CreateOperation::new(&world, "P1", TOOL, SrcRef::Entity("part".into()), pocket(true)).expect("create"));
            h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
        });
        let e = crate::model::find_by_name(&world, "P1").expect("op entity");
        assert_eq!(status_of(&world, &e), OpStatus::Stale, "the older path is not current");
        assert!(crate::posting::post_setup_unwritten(&world).is_err(), "a stale path must refuse to post");
        h.execute(&world, GenerateOperation::new(&world, "P1").expect("regenerate"));
        assert_eq!(status_of(&world, &e), OpStatus::Ok);
    }
}
