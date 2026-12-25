//! #4890: an external thread on the V2 path planner beside the old planner.
//! Beside a boss V2 writes each arc in and out in pieces, so the checks that
//! read those moves (the cleared stock round the boss, the crest law, the
//! neighbour law) run here on a V2 path, with the simulation and the hold.
//! Provenance: our own tests, from the pre-read of #8937; the fixtures are
//! those of `thread_boss.rs` (#985).
//!
//! Gate map (#4890): covers app::operation (generate/v2/thread, thread_entry,
//! thread_boss).

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{CreateOperation, GenerateOperation, ImportModel};
use camcraft_app::operation::SrcRef;
use camcraft_app::posting::verification_gate;
use camcraft_app::stock_sim::simulate_document;
use flecs_ecs::prelude::World;

use super::thread_support::boss::*;
use super::thread_support::{MULTI, SINGLE, blocking};
use super::*;

/// The thread of a boss of `radius`, made and not generated.
fn create(world: &World, h: &mut History, tool: &str, radius: f64) {
    let pitch = (tool == SINGLE).then_some(1.5);
    let op = CreateOperation::new(world, OP, tool, SrcRef::Entity("stud".into()), external(vec![boss(radius)], pitch, ThreadHand::Right, true));
    h.execute(world, op.expect("create the thread"));
}

/// The least distance of the axis of the mill from the axis of the boss.
fn nearest(path: &Toolpath) -> f64 {
    let orbit = path.moves.iter().filter(|m| m.arc.is_some_and(|a| a.center.x.hypot(a.center.y) < 1e-9));
    orbit.map(|m| m.to.x.hypot(m.to.y)).fold(f64::INFINITY, f64::min)
}

#[test]
fn v2_thread_cuts_a_boss_as_the_old_planner_does_and_is_held() {
    // M8 x 1.25 with the multi-form mill, M10 x 1.5 with the single-form mill.
    for (tool, radius) in [(MULTI, 4.0), (SINGLE, 5.0)] {
        let (world, mut h) = stud_world(stud(radius, Vec::new()));
        create(&world, &mut h, tool, radius);
        let old = replan(&world, &mut h, false).expect("v1 generates");
        assert_eq!(verification_gate(&world), Vec::<String>::new(), "{tool}: v1 posts");
        let path = replan(&world, &mut h, true).expect("v2 generates");
        assert_ne!(old.moves, path.moves);
        assert!((nearest(&path) - nearest(&old)).abs() < 1e-5, "{tool}: {} and {}", nearest(&path), nearest(&old));
        assert!(path.moves.iter().all(|m| m.to.z >= SHOULDER - 1e-6), "{tool}: the tip keeps the shoulder");
        assert_eq!(blocking(&world), Vec::<String>::new(), "{tool}: the generator's own verdict");
        // The switch makes the path of the roughing old too, and V2 plans no
        // whole model: beside the hold, the gate names that old path only. So
        // the simulation is read by itself.
        let (held, other): (Vec<_>, Vec<_>) = verification_gate(&world).into_iter().partition(|p| *p == hold());
        assert_eq!(held.len(), 1, "{tool}: {other:?}");
        assert!(other.iter().all(|p| p.contains("Rough1: inputs moved since generation")), "{tool}: {other:?}");
        let sim = simulate_document(&world).expect("the program simulates");
        assert_eq!(sim.dev.gouge_cells, 0, "{tool}: worst {:.3} mm at {:?}", sim.dev.max_gouge, sim.dev.max_gouge_at);
    }
}

#[test]
fn v2_thread_refuses_a_boss_that_stands_in_stock_as_the_old_planner_does() {
    // Nothing ahead cut the block round the boss.
    let (world, mut h) = stud_bare(stud(4.0, Vec::new()));
    create(&world, &mut h, MULTI, 4.0);
    for v2 in [false, true] {
        let e = replan(&world, &mut h, v2).expect_err("the boss is not cleared");
        assert!(e.contains("the boss at (0.000, 0.000) is not cleared"), "v2 {v2}: {e}");
    }
}

#[test]
fn a_wall_beside_the_boss_gets_the_same_verdict_on_a_v2_path() {
    // The rib of `thread_boss.rs`: 9.6 mm from the axis it stands 0.14 mm in
    // the sweep of the first pass, and 9.8 mm from the axis it is clear.
    for (x1, gouged) in [(-9.6, true), (-9.8, false)] {
        let (world, mut h) = stud_bare(stud(4.0, rib(-12.0, x1, 2.0, 16.0)));
        // The roughing follows a model without the rib.
        h.execute(&world, ImportModel::from_mesh("core", stud(4.0, Vec::new())));
        let rough = CreateOperation::new(&world, "Rough1", ENDMILL, SrcRef::Entity("core".into()), clearing(SHOULDER, 0.0));
        h.execute(&world, rough.expect("create the roughing"));
        h.execute(&world, GenerateOperation::new(&world, "Rough1").expect("generate the roughing"));
        create(&world, &mut h, MULTI, 4.0);
        for v2 in [false, true] {
            replan(&world, &mut h, v2).expect("generates");
            let warns = blocking(&world);
            assert_eq!(!warns.is_empty(), gouged, "rib at {x1}, v2 {v2}: {warns:?}");
            assert!(warns.iter().all(|w| w.contains("cuts past the finish surface")), "rib at {x1}, v2 {v2}: {warns:?}");
        }
    }
}
