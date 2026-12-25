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
use camcraft_app::geo2d::Point2;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpType, SrcRef, seed_params};
use camcraft_app::posting::verification_gate;
use camcraft_app::stock_sim::simulate_document;
use flecs_ecs::prelude::World;

use super::thread_support::boss::{TOP, *};
use super::thread_support::{MULTI, SINGLE, blocking};
use super::*;

/// The thread of a boss of `radius`, made and not generated.
fn create(world: &World, h: &mut History, tool: &str, radius: f64) {
    let pitch = (tool == SINGLE).then_some(1.5);
    let op = CreateOperation::new(world, OP, tool, SrcRef::Entity("stud".into()), external(vec![boss(radius)], pitch, ThreadHand::Right, true));
    h.execute(world, op.expect("create the thread"));
}

/// Sixteen slots of the 10 mm end mill, each a tangent of the boss, down to the
/// shoulder: they leave 0.1 mm at the corners between them. (Four leave the
/// corners of a square, and the thread is refused there.) V2 does not plan a Slot, so its path stays current when the switch is on, and
/// the whole program is judged under V2. (The switch makes a Contour old.)
fn clear_by_slots(world: &World, h: &mut History, radius: f64) {
    let c = radius + 5.0;
    for k in 0..16 {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / 16.0).sin_cos();
        let at = |along: f64| Point2::new(c * cos - along * sin, c * sin + along * cos);
        let mut p = seed_params(OpType::Slot.ordinal());
        if let OpParams::Slot { a, b, width, clearance_z, retract_z, top_z, bottom_z, stepdown, entry, .. } = &mut p {
            (*a, *b, *width, *stepdown) = (at(-c), at(c), 10.0, 2.5);
            (*clearance_z, *retract_z) = (Height::fixed(TOP + 10.0), None);
            (*top_z, *bottom_z) = (Height::fixed(TOP), Height::fixed(SHOULDER));
            *entry = Entry3D::Ramp;
        }
        let name = format!("Rough{}", k + 1);
        let op = CreateOperation::new(world, &name, ENDMILL, SrcRef::Entity("stud".into()), p);
        h.execute(world, op.expect("create a slot"));
        h.execute(world, GenerateOperation::new(world, &name).expect("generate a slot"));
    }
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
        let (world, mut h) = stud_bare(stud(radius, Vec::new()));
        clear_by_slots(&world, &mut h, radius);
        create(&world, &mut h, tool, radius);
        let old = replan(&world, &mut h, false).expect("v1 generates");
        assert_eq!(verification_gate(&world), Vec::<String>::new(), "{tool}: v1 posts");
        let path = replan(&world, &mut h, true).expect("v2 generates");
        assert_ne!(old.moves, path.moves);
        assert!((nearest(&path) - nearest(&old)).abs() < 1e-5, "{tool}: {} and {}", nearest(&path), nearest(&old));
        assert!(path.moves.iter().all(|m| m.to.z >= SHOULDER - 1e-6), "{tool}: the tip keeps the shoulder");
        assert_eq!(blocking(&world), Vec::<String>::new(), "{tool}: the generator's own verdict");
        assert_eq!(verification_gate(&world), vec![hold()], "{tool}: only the hold stands");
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
