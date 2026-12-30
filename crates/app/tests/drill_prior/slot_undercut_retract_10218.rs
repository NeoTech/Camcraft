//! #10218: a Slot Undercut whose Retract is under the stock top goes down into uncut stock at rapid (move 1) or at plunge when Retract is over the stock top (move 2), and must be refused by the verifier and blocked from posting. An entry station whose head disc clears the stock posts cleanly.
//! Provenance: our own synthetic fixture (100 x 60 x 20 box, 20 mm T-slot cutter); no vendor material.
//!
//! Gate map (#10218): covers app::operation::material_source, app::operation::generate,
//! app::operation::stamp, app::operation::stamp_10218, sim::verify::undercut, app::posting.

use camcraft_app::operation::SlotUndercutOp;
use camcraft_app::tools::ToolKind;
use camcraft_app::verify::Warning;

use super::*;

fn status(world: &World) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, "Under").expect("op"))
}

fn job(retract: f64, run_in: f64, pocket_entry: bool) -> (World, Vec<Warning>, Vec<MoveKind>, Result<(), String>) {
    let world = new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let cutter = camcraft_app::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
    h.execute(&world, AddTool::new(&world, "TS", cutter).expect("t-slot"));
    if pocket_entry {
        add_tool(&world, &mut h, "EM-0800-4FL");
        let entry_slot = OpParams::Slot {
            links: Links::PLANAR,
            a: Point2::new(-55.0, -15.0),
            b: Point2::new(-55.0, 15.0),
            width: 45.0,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(30.0),
            retract_z: None,
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(14.0),
            stepdown: 6.0,
            stepover: 4.0,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            extend_start: 0.0,
            extend_end: 0.0,
            floor_radius: 0.0,
            picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "ClearEntry", "EM-0800-4FL", SrcRef::Stock, entry_slot).expect("clear op"));
        h.execute(&world, GenerateOperation::new(&world, "ClearEntry").expect("clear generates"));
    }
    let under = OpParams::SlotUndercut(SlotUndercutOp {
        a: Point2::new(-30.0, 0.0),
        b: Point2::new(30.0, 0.0),
        bulge: 0.0,
        width: 24.0,
        run_in,
        neck_slot: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Some(Height::fixed(retract)),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(14.0),
        stepover: 4.0,
        feed: 120.0,
        plunge_feed: 60.0,
        climb: true,
        picks: Default::default(),
    });
    h.execute(&world, CreateOperation::new(&world, "Under", "TS", SrcRef::Stock, under).expect("undercut op"));
    h.execute(&world, GenerateOperation::new(&world, "Under").expect("undercut generates"));
    let e = model::find_by_name(&world, "Under").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("path");
    let kinds: Vec<MoveKind> = tp.path.moves.iter().map(|m| m.kind).collect();
    let warns = tp.warnings.clone();
    let post = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|err| format!("{err:?}"));
    (world, warns, kinds, post)
}

#[test]
fn a_slot_undercut_retract_under_stock_top_gives_finding_on_move_1_and_refuses_post() {
    let (_, warns, kinds, post) = job(18.0, 15.0, false);
    assert_eq!(kinds.get(1), Some(&MoveKind::Rapid), "move 1 is the rapid down to Retract: {kinds:?}");
    assert!(
        warns.iter().any(|w| matches!(w, Warning::UndercutLift { at: 1 } | Warning::RapidInStock { at: 1 })),
        "move 1 must hold a finding: {warns:?}"
    );
    assert!(warns.iter().any(|w| matches!(w, Warning::UndercutLift { at: 1 })), "law (g) on move 1: {warns:?}");
    let why = post.expect_err("post must be refused");
    assert!(why.contains("Under: move 1 moves the undercut cutter in Z"), "the refusal names the move: {why}");
}

#[test]
fn a_slot_undercut_clear_of_stock_with_run_in_35_posts_without_findings() {
    for retract in [18.0, 25.0] {
        let (world, warns, _, post) = job(retract, 35.0, false);
        assert!(warns.is_empty(), "retract {retract} with run-in 35 must have no findings: {warns:?}");
        assert_eq!(status(&world), OpStatus::Ok);
        assert!(post.is_ok(), "retract {retract} with run-in 35 must post: {post:?}");
    }
}

#[test]
fn a_slot_undercut_with_retract_over_stock_top_pins_finding_on_plunge_move_2() {
    let (_, warns, kinds, post) = job(25.0, 15.0, false);
    assert_eq!(kinds.get(1), Some(&MoveKind::Rapid), "move 1 is the rapid to Z25: {kinds:?}");
    assert_eq!(kinds.get(2), Some(&MoveKind::Plunge), "move 2 is the plunge into stock: {kinds:?}");
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::UndercutLift { at: 1 } | Warning::RapidInStock { at: 1 })),
        "move 1 above stock top must have no finding: {warns:?}"
    );
    assert!(
        warns.iter().any(|w| matches!(w, Warning::UndercutLift { at: 2 })),
        "move 2 plunge into stock must emit UndercutLift: {warns:?}"
    );
    let why = post.expect_err("post must be refused");
    assert!(why.contains("Under: move 2 moves the undercut cutter in Z"), "the refusal names the move: {why}");
}

#[test]
fn a_slot_undercut_retract_after_clearing_entry_station_posts() {
    let (world, warns, _, post) = job(18.0, 15.0, true);
    assert!(warns.is_empty(), "cleared entry station must acquit: {warns:?}");
    assert_eq!(status(&world), OpStatus::Ok);
    assert!(post.is_ok(), "cleared entry station must post: {post:?}");
}
