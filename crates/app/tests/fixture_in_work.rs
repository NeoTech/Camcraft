//! #9034: a fixture that is drawn inside the part or inside the uncut
//! stock does not post silently. The move still warns and is never
//! refused; the post is refused by name, with both bodies and a point.
//! Steel that only touches, steel on a block that is already cut, and a
//! reference body beside the job stay quiet.
//! Provenance: our own bars and boxes over plain clamping practice
//! (machine-tool handbooks); no vendor material consulted.
//!
//! Gate map (#9034): covers app::fixture_in_work, app::fixture_clash,
//! app::posting (the `fixture_in_work` gate kind).
//! Lane shape (M4.4): all tests here run in seconds.
//! The chuck tests are in `fixture_in_work_chuck.rs` and the tests of
//! meshes and setups in `fixture_in_work_edges.rs` (#9765).

mod fixture_in_work_common;

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History, MoveFixture, MoveModel,
};
use camcraft_app::fixture_in_work::{CUT_STOCK_WHY, FIXTURE_IN_WORK, judge};
use camcraft_app::geometry::quat_from_euler;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::schema::Location;
use camcraft_app::tools::catalog;
use fixture_in_work_common::*;

#[test]
fn a_strap_drawn_in_the_stock_holds_the_post_by_name() {
    let (world, mut h) = job(16.0);
    bar(&world, &mut h, 100.0, 5.0, 15.0, "Setup1");
    let held = held(&world);
    assert_eq!(held.len(), 1, "{held:?}");
    let line = &held[0];
    assert!(line.contains("fixture 'bar'") && line.contains("the part 'part'") && line.contains("the stock '"), "{line}");
    let Err(why) = posting::post_setup_unwritten(&world) else { panic!("the job posts with a strap in the stock") };
    assert!(why.contains(FIXTURE_IN_WORK), "{why}");
}

#[test]
fn a_strap_in_the_stock_allowance_only_names_the_stock() {
    let (world, mut h) = job(23.0);
    // Z 11..21: over the part (top 10), 1 mm in the block (top 12).
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup1");
    let held = held(&world);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(held[0].contains("the stock '") && !held[0].contains("the part '"), "{held:?}");
}

#[test]
fn a_strap_on_the_stock_is_quiet() {
    let (world, mut h) = job(23.0);
    bar(&world, &mut h, 100.0, 12.0, 22.0, "Setup1");
    assert_eq!(problems(&world), Vec::<String>::new());
    assert!(held(&world).is_empty());
}

#[test]
fn bars_of_each_length_through_the_part_are_held() {
    for long in [100.0, 60.0, 40.0, 26.0] {
        let (world, mut h) = job(11.0);
        bar(&world, &mut h, long, 0.0, 10.0, "Setup1");
        let held = held(&world);
        assert!(held.len() == 1 && held[0].contains("the part 'part'"), "{long} mm: {held:?}");
    }
}

#[test]
fn a_bar_under_the_part_is_quiet() {
    let (world, mut h) = job(11.0);
    bar(&world, &mut h, 100.0, -10.0, 0.0, "Setup1");
    assert_eq!(problems(&world), Vec::<String>::new());
}

#[test]
fn a_move_into_the_work_warns_and_lands_at_each_angle() {
    let (world, mut h) = job(16.0);
    bar(&world, &mut h, 100.0, 40.0, 50.0, "Setup1");
    assert!(problems(&world).is_empty());
    for deg in [0.0f64, 17.0, 45.0, 80.0] {
        let rot = quat_from_euler(0.0, 0.0, deg.to_radians());
        let c = MoveFixture::new(&world, "bar", Location { pos: p(0.0, 0.0, -40.0), rot }).expect("a warning is no refusal");
        let w = c.warning().unwrap_or_else(|| panic!("{deg} degrees: no warning")).to_owned();
        assert!(w.contains("'part' would sit inside the fixture 'bar'"), "{w}");
        assert!(w.contains("would sink into the fixture 'bar'"), "{w}");
        h.execute(&world, c);
        assert_eq!(held(&world).len(), 1, "{deg} degrees");
        h.undo(&world);
        assert!(problems(&world).is_empty(), "undo puts the bar back");
    }
    let c = MoveModel::new(&world, "part", at(0.0, 0.0, 40.0)).expect("a warning is no refusal");
    assert!(c.warning().is_some_and(|w| w.contains("fixture 'bar'")), "{:?}", c.warning());
}

#[test]
fn the_block_of_a_later_setup_in_the_same_hold_keeps_its_cuts() {
    // Setup1 cuts the block down to Z 10; the strap of Setup2 lies on that
    // face, inside the block as Setup2 declares it.
    let (world, mut h) = job(10.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, block(&world));
    face_op(&world, &mut h, "Face2", 21.0);
    bar(&world, &mut h, 100.0, 10.0, 20.0, "Setup2");
    assert_eq!(problems(&world), Vec::<String>::new());
    // Nobody compares the strap with what is left, and the gate says so.
    let said = posting::verification_report(&world).not_judged.unwrap_or_default();
    assert!(said.contains("setup 'Setup2': fixture 'bar' against the stock '") && said.contains(CUT_STOCK_WHY), "{said}");
    // The part is material in each setup.
    h.execute(&world, MoveFixture::new(&world, "bar", at(0.0, 0.0, -3.0)).expect("down"));
    let found = problems(&world);
    assert!(found.len() == 1 && found[0].starts_with("setup 'Setup2': ") && found[0].contains("the part 'part'"), "{found:?}");
    assert!(!found[0].contains("the stock '"), "{found:?}");
}

/// Setup2 in the hold of Setup1 with a face pass over the stock, with a
/// block of its own or the copy that a new setup gets.
fn second_setup(world: &World, h: &mut History, own_block: bool) {
    h.execute(world, CreateSetup::new(world, None, Some("Setup1")).expect("Setup2"));
    if own_block {
        h.execute(world, block(world));
    }
    face_op(world, h, "Face2", 23.0);
}

fn suppress(world: &World, h: &mut History, name: &str) {
    h.execute(world, EditOperationParams::with_suppressed(world, name, true).expect("suppress"));
}

#[test]
fn a_strap_of_a_second_setup_in_the_same_hold_is_never_left_out() {
    // Setup1 goes over the stock (Z 23) or cuts it to Z 11, and the strap of
    // Setup2 is 1 or 1.5 mm in the block: refused or named, never silent.
    for (cut_z, z0, own_block) in [(23.0, 11.0, true), (23.0, 11.0, false), (11.0, 10.5, true), (11.0, 10.5, false)] {
        let (world, mut h) = job(cut_z);
        second_setup(&world, &mut h, own_block);
        bar(&world, &mut h, 100.0, z0, z0 + 10.0, "Setup2");
        let report = posting::verification_report(&world);
        let said = report.not_judged.unwrap_or_default();
        assert!(said.contains("fixture 'bar' against the stock '"), "cut {cut_z}, strap {z0}, own block {own_block}: {said}");
        // On the block it touches only, and there is nothing to say.
        h.execute(&world, MoveFixture::new(&world, "bar", at(0.0, 0.0, 12.0 - z0)).expect("up"));
        assert!(judge(&world).not_judged.is_none() && problems(&world).is_empty(), "on the stock: {:?}", judge(&world));
    }
}

#[test]
fn a_block_that_no_operation_of_the_program_cut_is_judged_in_the_second_setup() {
    let stock_only = |world: &World, what: &str| {
        let held = held(world);
        assert!(held.len() == 1 && held[0].starts_with("setup 'Setup2': ") && held[0].contains("the stock '"), "{what}: {held:?}");
        assert!(judge(world).not_judged.is_none(), "{what}");
    };
    // The cut of Setup1 is suppressed: it is not in the program.
    let (world, mut h) = job(10.0);
    second_setup(&world, &mut h, true);
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup2");
    assert!(held(&world).is_empty(), "the block is cut");
    suppress(&world, &mut h, "Face1");
    stock_only(&world, "suppressed");
    // Setup1 has a probe operation only.
    let (world, mut h) = job(10.0);
    suppress(&world, &mut h, "Face1");
    let probe = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("probe");
    h.execute(&world, AddTool::new(&world, "PRB-0400", probe).expect("add probe"));
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PRB-0400", SrcRef::Stock, touch()).expect("probe op"));
    h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate probe"));
    second_setup(&world, &mut h, true);
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup2");
    stock_only(&world, "probe");
}

/// One touch on the top of the stock.
fn touch() -> OpParams {
    OpParams::Probe {
        clearance_z: Height::fixed(40.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [0.0, 0.0, 12.0],
        radius: 10.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: None,
        tolerance: 0.5,
    }
}

#[test]
fn a_setup_with_only_suppressed_operations_is_not_in_the_program() {
    let (world, mut h) = job(23.0);
    second_setup(&world, &mut h, true);
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup1");
    assert_eq!(problems(&world).len(), 1);
    suppress(&world, &mut h, "Face1");
    assert_eq!(problems(&world), Vec::<String>::new());
}

