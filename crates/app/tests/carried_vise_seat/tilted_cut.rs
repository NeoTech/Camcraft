//! #10478: after a tilted cut in an earlier setup, `rest::entered_body` errors
//! because the column engine refuses a posed move. Previously `Stock::of`
//! returned `None` and let a fixture standing inside the carried stock post
//! silently. One rule for the class: return `None` only where
//! `rest::carry_refusal` also refuses; otherwise check `rest::entered_upright_body`
//! (a superset of the real stock) to clear fixtures provably outside it, and
//! hold every other fixture by name with `FIXTURE_HOLD_NOT_JUDGED`.
//!
//! Provenance: our own tests over the shipped `linuxcnc-4axis.mch` machine file.

use camcraft_app::commands::{
    LoadMachine, MarkOperationReviewed, MoveFixture, SetSetupWcsFromPivot,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::fixture_carried::FIXTURE_HOLD_NOT_JUDGED;
use camcraft_app::operation::Tilt;

use super::*;

const DRILL: &str = "DR-0400";

fn tilted_face(cut: f64, tilt: Option<Tilt>) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt,
        blend_turns: false,
        blend_radius: None,
        stepover: 6.0,
        clearance_z: Height::fixed(45.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn drill_at_origin() -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(45.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: Some(Height::fixed(14.0)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![Hole {
            xy: camcraft_app::geo2d::Point2::new(0.0, 0.0),
            radius: 2.0,
            entry_z: 20.0,
            floor_z: 14.0,
            through: false,
            stepped: false,
        }],
        cross: Vec::new(),
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

fn review_if_needed(world: &World, h: &mut History, name: &str) {
    if let Ok(cmd) = MarkOperationReviewed::new(world, name) {
        h.execute(world, cmd);
    }
}

fn setup_repro(tilt: Option<Tilt>, cut_z: f64, strap_box: (Point3, Point3)) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let mch = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/machines/linuxcnc-4axis.mch");
    h.execute(&world, LoadMachine::from_file(&world, &mch).expect("load linuxcnc-4axis.mch"));

    // Part: cube from (-2, -2, 8) to (2, 2, 12).
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::new(-2.0, -2.0, 8.0), Point3::new(2.0, 2.0, 12.0))),
    );
    for (name, _) in [(TOOL, ()), (DRILL, ())] {
        let tool = catalog()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| t)
            .unwrap_or_else(|| panic!("tool {name}"));
        h.execute(&world, AddTool::new(&world, name, tool).expect(name));
    }

    // S1: box stock 40 x 20 x 20 at origin, square to axes.
    h.execute(&world, CreateSetup::new(&world, Some("S1"), None).expect("S1"));
    activate(&world, &mut h, "S1");
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 20.0 }, Location::default())
            .expect("stock"),
    );

    // S2 from S1: turn part (180, 0, 0) about its centre; takes over what S1 leaves.
    h.execute(&world, CreateSetup::new(&world, Some("S2"), Some("S1")).expect("S2"));
    h.execute(
        &world,
        AlignPartToSetup::turn(&world, "S2", [180.0, 0.0, 0.0], TurnPivot::PartCentre)
            .expect("turn S2"),
    );

    // Rotary pivot [0, 0, 0] for S1 and S2.
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "S1", Some([0.0; 3])).expect("pivot S1"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "S2", Some([0.0; 3])).expect("pivot S2"));

    // Strap fixture of S2.
    h.execute(&world, ImportModel::from_mesh("strap", cube(strap_box.0, strap_box.1)));
    h.execute(&world, TagFixture::new(&world, "strap", Some("S2")).expect("tag strap"));

    // S1: Face; S2: Drill at (0, 0).
    activate(&world, &mut h, "S1");
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, tilted_face(cut_z, tilt))
            .expect("Face1"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen Face1"));
    review_if_needed(&world, &mut h, "Face1");

    activate(&world, &mut h, "S2");
    h.execute(
        &world,
        CreateOperation::new(&world, "Drill1", DRILL, part(), drill_at_origin())
            .expect("Drill1"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("gen Drill1"));
    review_if_needed(&world, &mut h, "Drill1");

    (world, h)
}

fn a90() -> Tilt {
    Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] }
}

fn strap_in_stock() -> (Point3, Point3) {
    (Point3::new(5.0, 5.0, 5.0), Point3::new(25.0, 9.0, 8.0))
}
// S1 stock spans X in -20..20, Y in -10..10, Z in 0..20; 10 mm clear past +X.
fn strap_clear() -> (Point3, Point3) {
    (Point3::new(30.0, 5.0, 5.0), Point3::new(50.0, 9.0, 8.0))
}

#[test]
fn tilted_face_in_earlier_setup_holds_strap_inside_stock() {
    let (world, _) = setup_repro(Some(a90()), 9.5, strap_in_stock());
    let gate = posting::verification_gate(&world);
    assert!(
        gate.iter().any(|l| l.contains("fixture 'strap'") && l.contains(FIXTURE_HOLD_NOT_JUDGED)),
        "expected strap to be held as not judged, got: {gate:?}"
    );
    assert!(
        posting::post_setup_unwritten(&world).is_err(),
        "post must be refused when strap stands inside carried stock after tilted cut"
    );
}

#[test]
fn upright_face_in_earlier_setup_holds_strap_three_mm_deep() {
    let (world, _) = setup_repro(None, 19.0, strap_in_stock());
    let gate = posting::verification_gate(&world);
    assert!(
        gate.iter().any(|l| l.contains("fixture 'strap' stands inside the stock carried from setup 'S1' (3.00 mm deep)")),
        "expected 3.00 mm deep carried-stock hold, got: {gate:?}"
    );
    assert!(posting::post_setup_unwritten(&world).is_err());
}

#[test]
fn tilted_face_in_earlier_setup_with_strap_ten_mm_away_is_clear() {
    let (world, _) = setup_repro(Some(a90()), 9.5, strap_clear());
    let gate = posting::verification_gate(&world);
    assert!(
        !gate.iter().any(|l| l.contains("fixture 'strap'")),
        "strap 10 mm away from the uncut/upright block is provably clear, got: {gate:?}"
    );
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "expected clear tilted job to post, got: {posted:?}");
}

#[test]
fn way_out_from_tilted_carried_hold_lets_job_post() {
    let (world, mut h) = setup_repro(Some(a90()), 9.5, strap_in_stock());
    let gate = posting::verification_gate(&world);
    let line = gate
        .iter()
        .find(|l| l.contains("fixture 'strap'") && l.contains(FIXTURE_HOLD_NOT_JUDGED))
        .unwrap_or_else(|| panic!("expected hold line, got: {gate:?}"))
        .clone();
    assert!(
        line.contains("give 'S2' its own stock") && line.contains("clear"),
        "expected actionable way out in hold line, got: {line}"
    );

    // Follow the named way out: give S2 its own stock and move the strap clear of it.
    activate(&world, &mut h, "S2");
    h.execute(
        &world,
        camcraft_app::commands::SetSetupStockSource::new(
            &world,
            "S2",
            camcraft_app::setup_stock::StockSource::Own,
        )
        .expect("own stock"),
    );
    h.execute(
        &world,
        MoveFixture::new(&world, "strap", at(25.0, 0.0, 0.0)).expect("move strap clear"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("regen Drill1"));
    review_if_needed(&world, &mut h, "Face1");
    review_if_needed(&world, &mut h, "Drill1");

    let gate = posting::verification_gate(&world);
    assert!(gate.is_empty(), "expected empty gate after way out, got: {gate:?}");
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "expected post to succeed after way out, got: {posted:?}");
}
