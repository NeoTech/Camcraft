//! #9295: the height over R that a path with a stated retract opens with, and the machine. `main`
//! posts the same operation with nothing stated and without that height, so a Z limit of the
//! machine is no reason to refuse it: the height stays inside the travel and the slide. A path that
//! is older than the machine is refused with the way out: generate the operation again.
//!
//! Provenance: our own fixtures and the shipped machine files. No vendor material.

use super::entry::{also, drill, first, job, path, PITCH, R, SHORTER, THICK};
use super::grid::{post, Job};
use camcraft_app::commands::{CreateSetup, EditOperationParams, GenerateOperation, History, LoadMachine, RenameOperation, SetOperationSetup, SetWcsOrigin};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geometry::Point3;
use camcraft_app::{machine, model};
use camcraft_app::posting::verify_report;
use camcraft_app::schema::Location;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

/// The 3-axis mill with its Z axis changed.
fn mill(change: impl Fn(&mut machine::AxisLimits)) -> machine::Machine {
    let mut mch = machine::parse_mch(include_str!("../../../../assets/machines/vmc.mch")).expect("the mill");
    change(mch.axes.iter_mut().find(|a| a.name == "Z").expect("a Z axis"));
    mch
}

fn mount(world: &World, m: machine::Machine) {
    History::default().execute(world, LoadMachine::new(world, "mounted.mch".into(), Some(m)).expect("machine"));
}

fn generate(world: &World, name: &str) {
    History::default().execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// The length of a tool, from the spindle nose to its tip.
fn gauge(tool: &str) -> f64 {
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    45.0 + t.shank_len + t.holder_len - if tool == "DR-0600" { 0.0 } else { SHORTER }
}

/// The findings of the program, and whether it posts.
fn judged(world: &World, tag: &str) -> (String, bool) {
    let posted = post(world, &super::linuxcnc(), &format!("machine-{tag}"));
    let said = verify_report(world).problems.join("\n");
    assert_eq!(said.is_empty(), posted.is_ok(), "{tag}: {said} {posted:?}");
    (said, posted.is_ok())
}

/// The other Z limit of the machine check: the length of the slide, which the whole program must
/// fit on, with the length of each tool. The second operation reaches lower than the first, or a
/// longer tool makes room short: the height over R stays inside what is left.
#[test]
fn the_rapid_over_r_fits_the_slide_that_the_whole_program_stands_on() {
    let program = |slide: f64, tool: &str, depth: f64, retract: Option<f64>| {
        let world = first(drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], R, None), false);
        mount(&world, mill(|z| z.stroke = Some(slide)));
        generate(&world, "D1");
        also(&world, "D2", tool, drill(&job(CycleChoice::Peck), &[(PITCH, depth)], R, retract));
        let high = path(&world, "D2").moves[1].to.z;
        (high, verify_report(&world).problems, post(&world, &super::linuxcnc(), &format!("slide-{tool}-{slide}-{depth}")))
    };
    // From R to the lowest point: D1 is 12 mm deep, D2 as said; the drill point is not counted.
    for (tool, depth) in [("DR-0600", 12.0), ("DR-0600", 8.0), ("DR-0600", 16.0), ("DR-0500", 12.0)] {
        let (one, two) = (gauge("DR-0600"), gauge(tool));
        let need = (R + one).max(R + two) - (THICK - 12.0 + one).min(THICK - depth + two);
        // What the first operation leaves over R when its gauge line is the higher one.
        let spare = (one - two).max(0.0);
        for (left, over) in [(5.0, 1.0), (0.4, (0.4 + spare).min(1.0))] {
            let (_, none, plain) = program(need + left, tool, depth, None);
            assert!(none.is_empty() && plain.is_ok(), "{tool}, {depth} deep, {left} mm left, none stated: {none:?} {plain:?}");
            let (high, said, posted) = program(need + left, tool, depth, Some(0.2));
            assert!(said.is_empty() && posted.is_ok(), "{tool}, {depth} deep, {left} mm left: {said:?} {posted:?}");
            assert!((high - R - over).abs() < 1e-3, "{tool}, {depth} deep, {left} mm left: the path goes to Z{high}");
        }
    }
}

/// A machine whose Z travel ends a little over R. `main` posts the job with nothing stated, so
/// the height over R is not a reason to refuse it with a retract: the path stays in the travel.
/// Only where not even 0.01 mm is left is the operation refused, by name.
#[test]
fn the_rapid_over_r_stays_inside_the_machines_z_travel() {
    let on = |top: f64, retract: Option<f64>| {
        let world = first(drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], R, None), false);
        mount(&world, mill(|z| z.travel = Some((-300.0, top))));
        let mut h = History::default();
        let p = drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], R, retract);
        h.execute(&world, EditOperationParams::new(&world, "D1", p).expect("edit"));
        GenerateOperation::new(&world, "D1").map(|g| h.execute(&world, g)).map(|()| world).map_err(|e| e.to_string())
    };
    for (left, over) in [(50.0, 1.0), (1.0, 1.0), (0.4, 0.4), (0.01, 0.01)] {
        let world = on(R + left, Some(0.2)).unwrap_or_else(|e| panic!("{left} mm left: {e}"));
        let high = path(&world, "D1").moves[1].to.z;
        assert!((high - R - over).abs() < 2e-6, "{left} mm left: the path goes to Z{high}");
        let said = verify_report(&world).problems;
        assert!(said.is_empty(), "{left} mm left: {said:?}");
        let program = post(&world, &super::linuxcnc(), &format!("travel-{left}")).expect("posts");
        assert!(program.contains(&format!("Z{}\n", R + over)), "{left} mm left:\n{program}");
    }
    for left in [0.009, 0.0] {
        let world = on(R + left, None).expect("nothing stated");
        assert!(verify_report(&world).problems.is_empty() && post(&world, &super::linuxcnc(), &format!("travel-none-{left}")).is_ok(), "{left} mm left, none stated");
        let why = on(R + left, Some(0.2)).err().unwrap_or_else(|| panic!("{left} mm left: a height over R was found"));
        assert!(why.contains("at least 0.010 mm over the R plane") && why.contains(&format!("ends {left:.3} mm over it")) && why.contains("lower the R plane"), "{why}");
    }
}

/// The machine is mounted after the path was made, and its travel ends 0.3 mm over R: the shipped
/// Haas VF-2, its travel to Z508. The program with nothing stated posts. With a retract the path
/// goes 1 mm over R, so the machine check refuses it, and says to generate it again: then it posts.
#[test]
fn a_path_older_than_its_machine_is_refused_with_the_way_out() {
    let vf2 = || machine::parse_mch(include_str!("../../../../assets/machines/haas-vf2.mch")).expect("the VF-2");
    let top = vf2().axes.iter().find(|a| a.name == "Z").and_then(|z| z.travel).expect("a Z travel").1;
    let again = "generate D1 again";
    let on = |left: f64, retract: Option<f64>| {
        let world = first(drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], R, retract), false);
        History::default().execute(&world, SetWcsOrigin::new(&world, Location { pos: Point3::new(0.0, 0.0, R + left - top), ..Default::default() }).expect("the work offset"));
        generate(&world, "D1");
        assert!(judged(&world, "before").1, "no machine");
        mount(&world, vf2());
        world
    };
    assert!(judged(&on(0.3, None), "none").1, "nothing stated, 0.3 mm left");
    let world = on(0.3, Some(0.2));
    let (said, posts) = judged(&world, "older");
    assert!(!posts && said.contains(again) && said.contains("the stroke is"), "{said}");
    // A renamed operation is named as the list of operations shows it.
    History::default().execute(&world, RenameOperation::new(&world, "D1", "Long drill").expect("rename"));
    let (said, _) = judged(&world, "renamed");
    assert!(said.contains("Long drill: the path was generated") && said.contains("generate Long drill again"), "{said}");
    // The same three rapids in the path of an operation that states none (set by hand): `main`'s words alone.
    let plain = on(0.3, None);
    let e = model::find_by_name(&plain, "D1").expect("D1");
    let mut cache = model::toolpath_of(&plain, &e).expect("a path");
    let opening = path(&world, "D1").moves[..3].to_vec();
    cache.path.moves.splice(0..0, opening);
    plain.entity_from_id(e).set(cache);
    let (said, posts) = judged(&plain, "by-hand");
    assert!(!posts && said.contains("the stroke is") && !said.contains("chip-break"), "{said}");
    generate(&world, "D1");
    assert_eq!(judged(&world, "newer"), (String::new(), true), "generated again");
    assert!((path(&world, "D1").moves[1].to.z - R - 0.3).abs() < 2e-6);
    // Under 0.01 mm a new path does not help either: the refusal names what does.
    let (said, posts) = judged(&on(0.005, Some(0.2)), "nothing-left");
    assert!(!posts && !said.contains(again) && said.contains("lower the R plane, or clear the chip-break retract"), "{said}");
    // A lathe takes no stated retract, so a new path is no way out there.
    let world = first(drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], R, Some(0.2)), false);
    generate(&world, "D1");
    let mut lathe = machine::parse_mch(include_str!("../../../../assets/machines/lathe.mch")).expect("the lathe");
    lathe.axes.iter_mut().find(|a| a.name == "Z").expect("a Z axis").travel = Some((-300.0, R + 0.3));
    mount(&world, lathe);
    let (said, posts) = judged(&world, "lathe");
    assert!(!posts && said.contains("a turning machine") && said.contains("the stroke is") && !said.contains("more room") && !said.contains("retract"), "{said}");
    // Room enough: nothing to say. R itself over the travel: `main` refuses that too, and a new path does not help.
    assert!(judged(&on(1.0, Some(0.2)), "room").1);
    for retract in [None, Some(0.2)] {
        let (said, posts) = judged(&on(-0.3, retract), "over");
        assert!(!posts && said.contains("the stroke is") && !said.contains("chip-break"), "{retract:?}: {said}");
    }
    // The clearance plane over the travel, R under it: `main` refuses the way to R as well.
    let world = on(2.0, Some(0.2));
    let p = drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], R + 5.0, Some(0.2));
    History::default().execute(&world, EditOperationParams::new(&world, "D1", p).expect("edit"));
    generate(&world, "D1");
    let (said, posts) = judged(&world, "clearance-over");
    assert!(!posts && said.contains("the stroke is") && !said.contains("chip-break"), "{said}");
}

/// The same with the slide: the second operation comes later and reaches lower, so the first one's
/// height over R does not fit any more.
#[test]
fn an_operation_that_reaches_lower_later_asks_for_the_first_one_again() {
    let on = |retract: Option<f64>| {
        let world = first(drill(&job(CycleChoice::Peck), &[(0.0, 12.0)], R, retract), false);
        mount(&world, mill(|z| z.stroke = Some(R - THICK + 16.0 + 0.4)));
        generate(&world, "D1");
        assert!(judged(&world, "one").1, "the first operation alone");
        also(&world, "D2", "DR-0600", drill(&job(CycleChoice::Peck), &[(PITCH, 16.0)], R, retract));
        world
    };
    assert!(judged(&on(None), "two-none").1, "nothing stated");
    let world = on(Some(0.2));
    let (said, posts) = judged(&world, "two");
    assert!(!posts && said.contains("generate D1 again") && !said.contains("generate D2 again") && said.contains("the slide is"), "{said}");
    // A new path of the first operation puts the one after it out of date, as on `main`.
    generate(&world, "D1");
    generate(&world, "D2");
    assert_eq!(judged(&world, "two-again"), (String::new(), true), "D1 generated again");
}

/// The first operation has the longer tool and states the retract, the second one was drilled too
/// deep, so the slide is too short for the program, with nothing stated too. The slide has `free`
/// mm left over R when the second one is right. Its corrected depth is stored, not generated.
fn corrected(free: f64, too_deep: f64, retract: Option<f64>) -> World {
    let hole = |depth: f64| drill(&job(CycleChoice::Peck), &[(PITCH, depth)], R, None);
    let world = first(drill(&job(CycleChoice::Peck), &[(0.0, 6.0)], R, retract), false);
    let longer = gauge("DR-0600") - gauge("DR-0500");
    assert!(longer > 1.0, "the first tool is the longer one");
    mount(&world, mill(|z| z.stroke = Some(R - THICK + 12.0 + longer + free)));
    generate(&world, "D1");
    also(&world, "D2", "DR-0500", hole(12.0 + too_deep));
    let mut h = History::default();
    h.execute(&world, EditOperationParams::new(&world, "D2", hole(12.0)).expect("correct the depth"));
    world
}

/// The slide limit reads the paths of the other operations, and one of them can be out of date.
/// It refuses nothing at the generation: the corrected job posts, or it asks for the first one again.
#[test]
fn an_old_path_of_another_operation_refuses_no_generation() {
    for (free, too_deep) in [(5.0, 0.5), (5.0, 6.0), (1.0, 4.0), (0.3, 0.0), (0.3, 0.5), (0.3, 6.0)] {
        for both in [false, true] {
            let run = |retract: Option<f64>| {
                let world = corrected(free, too_deep, retract);
                if both {
                    // The user changes the first operation too.
                    let p = drill(&Job { peck: 3.0, ..job(CycleChoice::Peck) }, &[(0.0, 6.0)], R, retract);
                    History::default().execute(&world, EditOperationParams::new(&world, "D1", p).expect("edit"));
                }
                generate(&world, "D1");
                generate(&world, "D2");
                world
            };
            let tag = format!("free-{free}-deep-{too_deep}-{both}");
            assert!(judged(&run(None), &tag).1, "{tag}: nothing stated");
            let world = run(Some(0.2));
            let (said, posts) = judged(&world, &tag);
            // Only the short rapid is too much: 1 mm, while the old path left it no room.
            assert_eq!(posts, free >= 1.0 || too_deep == 0.0, "{tag}: {said}");
            if !posts {
                assert!(said.contains("generate D1 again") && !said.contains("clear the chip-break retract"), "{tag}: {said}");
                generate(&world, "D1");
                generate(&world, "D2");
                assert_eq!(judged(&world, &tag), (String::new(), true), "{tag}: generated again");
            }
        }
    }
}

/// A slide with less than 0.01 mm left over R, every path new: the generator refuses nothing, the
/// machine check holds the program and names what helps. With the retract cleared it posts.
#[test]
fn a_slide_with_nothing_left_over_r_is_held_at_the_post_with_what_helps() {
    for free in [0.0, 0.005] {
        let world = corrected(free, 0.0, Some(0.2));
        generate(&world, "D1");
        generate(&world, "D2");
        let (said, posts) = judged(&world, "nothing-left");
        assert!(!posts && said.contains("the slide is") && !said.contains("again"), "{free}: {said}");
        assert!(said.contains(&format!("D1: a stated chip-break retract opens with a rapid of at least 0.010 mm over the R plane (Top Z), and this machine has {free:.3} mm left over it in Z - lower the R plane, or clear the chip-break retract")), "{free}: {said}");
        let cleared = drill(&job(CycleChoice::Peck), &[(0.0, 6.0)], R, None);
        History::default().execute(&world, EditOperationParams::new(&world, "D1", cleared).expect("clear"));
        generate(&world, "D1");
        generate(&world, "D2");
        assert_eq!(judged(&world, "cleared"), (String::new(), true), "{free}: cleared");
    }
}

/// What counts on the slide: the other operations of the same setup. Not the operation's own old
/// path, which the new one replaces, and not an operation of another setup, which has its own span.
#[test]
fn the_slide_counts_the_other_operations_of_the_same_setup_and_no_other_path() {
    let shallow = || drill(&job(CycleChoice::Peck), &[(0.0, 6.0)], R, Some(0.2));
    let deep = |x: f64| drill(&job(CycleChoice::Peck), &[(x, 12.0)], R, Some(0.2));
    // 0.4 mm over R is left by a path that is 12 mm deep.
    let world = first(deep(0.0), false);
    mount(&world, mill(|z| z.stroke = Some(R - THICK + 12.0 + 0.4)));
    let over = || path(&world, "D1").moves[1].to.z - R;
    let near = |mm: f64| (over() - mm).abs() < 1e-3;
    let mut h = History::default();
    generate(&world, "D1");
    assert!(near(0.4), "its own depth: {}", over());
    h.execute(&world, EditOperationParams::new(&world, "D1", shallow()).expect("edit"));
    generate(&world, "D1");
    assert!(near(1.0), "its old path does not count: {}", over());
    also(&world, "D2", "DR-0600", deep(PITCH));
    generate(&world, "D1");
    assert!(near(0.4), "the other operation counts: {}", over());
    h.execute(&world, CreateSetup::new(&world, None, None).expect("the first setup"));
    h.execute(&world, CreateSetup::new(&world, Some("Other"), Some("Setup1")).expect("a second setup"));
    h.execute(&world, SetOperationSetup::new(&world, "D2", Some("Other")).expect("move"));
    generate(&world, "D1");
    assert!(near(1.0), "an operation of another setup does not count: {}", over());
}
