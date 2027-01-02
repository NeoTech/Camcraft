//! The scoped salt of #9241: the rings of a 2D Pocket, a 2D Offset and the
//! rings a 2D Adaptive falls back to post as lines an arc that is not
//! proved inside the verifier's reading of the wall. Only a radial stock
//! to leave under [`RING_BOW_LEAVE`] can move a path, so a cache made
//! before with such a leave reads Stale once. A Zigzag pocket and the
//! Trochoidal method fit no ring arcs; they, every larger leave and every
//! other kind keep their stamp. The parameters do not show which arcs
//! bow, so a program whose arcs all stayed reads Stale too.
//!
//! #9276: a path whose arcs go to chords after the generation has the arcs
//! of `main` ([`chorded`]). The script of the setup's post decides that
//! too, so a change to or from such a script reads Stale.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8136
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::cl::TiltedFrame;
use crate::machining2d::{AdaptiveMethod, PocketStrategy, RING_BOW_LEAVE};

/// Whether an older build could post a ring arc that this one posts as
/// lines.
pub(super) fn applies(params: &OpParams) -> bool {
    let leave = match params {
        OpParams::Pocket { strategy, stock_to_leave, .. } if *strategy != PocketStrategy::Zigzag => *stock_to_leave,
        OpParams::Offset2D { stock_to_leave, .. } => *stock_to_leave,
        OpParams::Adaptive2D { method, stock_to_leave, .. } if *method != AdaptiveMethod::Trochoidal => *stock_to_leave,
        _ => return false,
    };
    leave.is_nan() || leave < RING_BOW_LEAVE
}

/// Whether the arcs of an operation's path do not reach the machine as
/// arcs, so that its ring arcs stay those of `main`: a tilted plane has no
/// G2/G3 (`TiltedFrame::world_path`), and the setup's post script can post
/// chords ([`posts_chords`]).
pub(in crate::operation) fn chorded(world: &World, setup: Option<&str>, params: &OpParams, frame: Option<&TiltedFrame>) -> bool {
    applies(params) && (frame.is_some_and(|f| !f.is_upright()) || posts_chords(world, setup))
}

/// Whether the script of the setup's post names `linearizeArcs`. The name
/// is enough: a script may set it in `onOpen` from an option that only the
/// post knows. No script for a mill that we ship has it.
fn posts_chords(world: &World, setup: Option<&str>) -> bool {
    crate::posting::script_of(&crate::setup_mount::post_of(world, setup)).is_ok_and(|(_, text)| text.contains("linearizeArcs"))
}

/// Write the #9241 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !applies(params) || skip_salt() {
        return;
    }
    h.write(b"ring-arc-wall-bow-9241");
    if posts_chords(world, setup) {
        h.write(b"ring-arc-chords-9276");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: the digest of a document saved before the salt.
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
    use crate::commands::History;
    use crate::operation::{OpType, seed_params};

    fn op(kind: OpType, leave: f64) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Pocket { stock_to_leave, .. } | OpParams::Offset2D { stock_to_leave, .. } | OpParams::Adaptive2D { stock_to_leave, .. } = &mut p {
            *stock_to_leave = leave;
        }
        p
    }

    fn digest(p: &OpParams) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        write(&crate::world::new_world(), None, p, &mut h);
        h.finish()
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_ring_op_with_a_small_leave_only() {
        let empty = std::hash::DefaultHasher::new().finish();
        for kind in [OpType::Pocket, OpType::Offset2D, OpType::Adaptive2D] {
            for how in [PocketStrategy::OffsetRings, PocketStrategy::Waterline, PocketStrategy::Auto, PocketStrategy::Adaptive] {
                for leave in [0.0, 0.01, 0.019, -0.1, f64::NAN] {
                    let mut p = op(kind, leave);
                    if let OpParams::Pocket { strategy, .. } = &mut p {
                        *strategy = how;
                    }
                    assert_ne!(digest(&p), empty, "{kind:?} {how:?} leave {leave}: an old arc reads stale");
                }
                // The bound itself is out: the generator reads no arc there.
                for leave in [0.02, 0.3] {
                    let mut p = op(kind, leave);
                    if let OpParams::Pocket { strategy, .. } = &mut p {
                        *strategy = how;
                    }
                    assert_eq!(digest(&p), empty, "{kind:?} {how:?}: a leave of {leave} keeps its arcs");
                }
            }
        }
        let mut zigzag = op(OpType::Pocket, 0.0);
        if let OpParams::Pocket { strategy, .. } = &mut zigzag {
            *strategy = PocketStrategy::Zigzag;
        }
        assert_eq!(digest(&zigzag), empty, "Zigzag fits no ring arcs");
        let mut troch = op(OpType::Adaptive2D, 0.0);
        if let OpParams::Adaptive2D { method, .. } = &mut troch {
            *method = AdaptiveMethod::Trochoidal;
        }
        assert_eq!(digest(&troch), empty, "the Trochoidal loops are not ring arcs");
        for other in [OpType::Pocket3D, OpType::Contour, OpType::Face] {
            assert_eq!(digest(&seed_params(other.ordinal())), empty, "{other:?} keeps its stamp");
        }
    }

    /// An operation "R1" of `params` on a block.
    fn saved(params: &OpParams) -> World {
        saved_in(params, &[])
    }

    /// [`saved`] in the last of some setups.
    fn saved_in(params: &OpParams, setups: &[&str]) -> World {
        use crate::commands::{AddTool, CreateOperation, CreateSetup, ImportModel, SetStock};
        use crate::geometry::{Point3, cube};
        const TOOL: &str = "EM-1000-4FL";
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        for name in setups {
            h.execute(&world, CreateSetup::new(&world, Some(name), None).expect("setup"));
        }
        let stock = crate::stock::StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let src = crate::operation::SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "R1", TOOL, src, params.clone()).expect("create"));
        world
    }

    /// The stamp of the operation of [`saved`] as the program stands.
    fn read(world: &World) -> u64 {
        let e = crate::model::find_by_name(world, "R1").expect("R1");
        let op = crate::model::operation_of(world, &e).expect("operation");
        crate::operation::current_stamp(world, &op.tool, &op.src, &op.params, "R1", op.setup.as_deref()).expect("stamp").0
    }

    /// The stamp of [`saved`], now and as a build before the salt wrote it.
    fn stamps(params: &OpParams) -> (u64, u64) {
        let world = saved(params);
        let now = read(&world);
        SKIP_SALT.with(|c| c.set(true));
        let before = read(&world);
        SKIP_SALT.with(|c| c.set(false));
        (now, before)
    }

    // The salt is in the stamp that a saved operation is compared with:
    // a ring operation with a small leave reads Stale once, the same
    // operation with a leave that holds the bow keeps its status.
    #[test]
    fn the_stamp_of_a_saved_ring_operation_moves_with_a_small_leave_only() {
        for kind in [OpType::Pocket, OpType::Offset2D, OpType::Adaptive2D] {
            let (now, before) = stamps(&op(kind, 0.0));
            assert_ne!(now, before, "{kind:?} at stock to leave 0 goes Stale");
            let (now, before) = stamps(&op(kind, 0.3));
            assert_eq!(now, before, "{kind:?} at stock to leave 0.3 keeps its status");
        }
        let (now, before) = stamps(&seed_params(OpType::Contour.ordinal()));
        assert_eq!(now, before, "a contour keeps its status");
    }

    /// A post script of the user in a file: the LinuxCNC script that we
    /// ship, with the word that lets it write chords or without.
    struct Script(std::path::PathBuf);

    impl Script {
        fn new(tag: &str, chords: bool) -> Self {
            let s = Self(std::env::temp_dir().join(format!("camcraft-9276-{}-{tag}.cps", std::process::id())));
            s.write(chords);
            s
        }

        fn write(&self, chords: bool) {
            let word = if chords { "\nfunction later() { linearizeArcs = true; }\n" } else { "" };
            let ours = crate::posting::builtin_post_text("LinuxCNC").expect("the script");
            std::fs::write(&self.0, format!("{ours}{word}")).expect("the script");
        }

        fn post(&self) -> crate::schema::PostRef {
            crate::schema::PostRef::File(self.0.display().to_string())
        }
    }

    impl Drop for Script {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    // #9276: the user's own post script gets the word that lets it write
    // chords, or loses it, under an operation that is generated already:
    // Stale, where the arcs of the path can differ.
    #[test]
    fn a_script_that_can_write_chords_moves_the_stamp_with_a_small_leave_only() {
        for (leave, moves) in [(0.0, true), (0.3, false)] {
            let world = saved(&op(OpType::Offset2D, leave));
            let script = Script::new("document", false);
            History::default().execute(&world, crate::commands::SelectPost::new(&world, script.post()).expect("a post"));
            let arcs = read(&world);
            script.write(true);
            let chords = read(&world);
            assert_eq!(chords != arcs, moves, "stock to leave {leave}: it gets the word");
            script.write(false);
            assert_eq!(read(&world), arcs, "stock to leave {leave}: it loses the word");
        }
    }

    // The script is the one that the setup of the operation posts through:
    // where that setup has a post of its own, the one of the document says
    // nothing.
    #[test]
    fn the_script_of_the_setup_itself_moves_the_stamp_and_the_one_of_the_document_does_not() {
        use crate::commands::{SelectPost, SetSetupPost};
        let world = saved_in(&op(OpType::Offset2D, 0.0), &["First", "Second"]);
        let (document, own) = (Script::new("under-own", false), Script::new("own", false));
        let mut h = History::default();
        h.execute(&world, SelectPost::new(&world, document.post()).expect("a post"));
        h.execute(&world, SetSetupPost::new(&world, "Second", Some(own.post())).expect("a post of its own"));
        let arcs = read(&world);
        document.write(true);
        assert_eq!(read(&world), arcs, "the script of the document");
        own.write(true);
        assert_ne!(read(&world), arcs, "the script of the setup");
    }
}
