//! #10286: a fixture in a setup that carries stock from a turned block
//! (`OBLIQUE_STOCK`) holds the post when it cannot be proven clear of the
//! uncut turned block, and clears when it stands outside that block.
//! Provenance: synthetic cube part and rectangular strap over plain shop
//! practice.

use super::*;

use camcraft_app::commands::{MarkOperationReviewed, MoveFixture, SetStock};
use camcraft_app::drilling::Hole;
use camcraft_app::fixture_carried::{FIXTURE_HOLD_NOT_JUDGED, FIXTURE_IN_CARRIED, carried_fixture_problems};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::quat_from_axis_angle;
use camcraft_app::operation::{OpParams, OpType, seed_params};
use camcraft_app::stock_follow::OBLIQUE_STOCK;

const DRILL: &str = "DR-0400";

fn drill_params() -> OpParams {
    let mut params = seed_params(OpType::Drill as usize);
    if let OpParams::Drill { top_z, holes, .. } = &mut params {
        *top_z = Height::fixed(20.0);
        *holes = vec![Hole {
            xy: Point2::new(0.0, 0.0),
            radius: 2.0,
            entry_z: 20.0,
            floor_z: 12.0,
            through: false,
            stepped: false,
        }];
    }
    params
}

fn setup_turned_job(yaw_deg: f64, with_face: bool, strap_bounds: (Point3, Point3)) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let p = Point3::new;
    h.execute(&world, ImportModel::from_mesh("part", cube(p(-2.0, -2.0, 8.0), p(2.0, 2.0, 12.0))));
    h.execute(&world, CreateSetup::new(&world, Some("S1"), None).expect("S1"));
    let rot = if yaw_deg == 0.0 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        quat_from_axis_angle(2, yaw_deg.to_radians())
    };
    let loc = Location { pos: p(0.0, 0.0, 0.0), rot };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 20.0 }, loc).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("S2"), Some("S1")).expect("S2"));
    h.execute(&world, AlignPartToSetup::turn(&world, "S2", [180.0, 0.0, 0.0], TurnPivot::PartCentre).expect("turn"));
    h.execute(&world, ImportModel::from_mesh("strap", cube(strap_bounds.0, strap_bounds.1)));
    h.execute(&world, TagFixture::new(&world, "strap", Some("S2")).expect("strap"));
    let mill = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("mill");
    let drill = catalog().into_iter().find(|(n, _)| *n == DRILL).map(|(_, t)| t).expect("drill");
    h.execute(&world, AddTool::new(&world, TOOL, mill).expect("mill"));
    h.execute(&world, AddTool::new(&world, DRILL, drill).expect("drill"));
    if with_face {
        activate(&world, &mut h, "S1");
        op(&world, &mut h, "Face1", SrcRef::Stock, face(19.0));
        activate(&world, &mut h, "S2");
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Stock, drill_params()).expect("Drill1"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("Drill1"));
    (world, h)
}

#[test]
fn turned_block_holds_overlapping_strap_with_and_without_face() {
    let strap = (Point3::new(5.0, 5.0, 5.0), Point3::new(25.0, 9.0, 8.0));
    for with_face in [true, false] {
        let (world, _) = setup_turned_job(30.0, with_face, strap);
        let problems = carried_fixture_problems(&world);
        assert_eq!(problems.len(), 1, "with_face={with_face}: {problems:?}");
        let line = &problems[0];
        assert!(line.contains("fixture 'strap'"), "{line}");
        assert!(line.contains(FIXTURE_HOLD_NOT_JUDGED), "{line}");
        assert!(line.contains(OBLIQUE_STOCK), "{line}");
        assert!(line.contains("set the stock of 'S1' square to the axes"), "{line}");
        let gate = posting::verification_gate(&world);
        assert!(gate.iter().any(|p| p.contains("fixture 'strap'") && p.contains(FIXTURE_HOLD_NOT_JUDGED)), "{gate:?}");
        let post = posting::post_setup_unwritten(&world);
        assert!(post.is_err(), "with_face={with_face} posted unexpectedly");
    }
}

#[test]
fn square_block_at_zero_deg_still_holds_strap_inside_carried_stock() {
    let strap = (Point3::new(5.0, 5.0, 5.0), Point3::new(25.0, 9.0, 8.0));
    let (world, _) = setup_turned_job(0.0, true, strap);
    let gate = posting::verification_gate(&world);
    assert!(
        gate.iter().any(|p| p.contains("fixture 'strap'") && p.contains(FIXTURE_IN_CARRIED) && p.contains("3.00 mm deep")),
        "{gate:?}"
    );
    assert!(posting::post_setup_unwritten(&world).is_err());
}

#[test]
fn strap_ten_mm_away_from_turned_block_is_clear_and_posts() {
    // Rotated 40 x 20 box spans |x| <= 22.33; x >= 33 stands > 10 mm clear.
    let strap = (Point3::new(33.0, -2.0, 5.0), Point3::new(43.0, 2.0, 8.0));
    let (world, _) = setup_turned_job(30.0, true, strap);
    assert!(carried_fixture_problems(&world).is_empty(), "{:?}", carried_fixture_problems(&world));
    let gate = posting::verification_gate(&world);
    assert!(gate.is_empty(), "{gate:?}");
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "{posted:?}");
}

#[test]
fn way_out_from_hold_line_lets_turned_job_post() {
    let strap = (Point3::new(5.0, 5.0, 5.0), Point3::new(25.0, 9.0, 8.0));
    let (world, mut h) = setup_turned_job(30.0, true, strap);
    let held = carried_fixture_problems(&world);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(held[0].contains("set the stock of 'S1' square to the axes"), "{}", held[0]);
    assert!(posting::post_setup_unwritten(&world).is_err());

    // Follow the named way out: set S1's stock square (turning the part) and keep strap clear.
    activate(&world, &mut h, "S1");
    h.execute(&world, AlignPartToSetup::turn(&world, "S1", [0.0, 0.0, -30.0], TurnPivot::PartCentre).expect("turn part"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 20.0 }, Location::default()).expect("square stock"));
    activate(&world, &mut h, "S2");
    h.execute(&world, MoveFixture::new(&world, "strap", at(20.0, 0.0, 0.0)).expect("clear strap"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("regen Face1"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("regen Drill1"));
    h.execute(&world, MarkOperationReviewed::new(&world, "Face1").expect("review Face1"));
    h.execute(&world, MarkOperationReviewed::new(&world, "Drill1").expect("review Drill1"));

    assert!(carried_fixture_problems(&world).is_empty(), "{:?}", carried_fixture_problems(&world));
    let gate = posting::verification_gate(&world);
    assert!(gate.is_empty(), "{gate:?}");
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "{posted:?}");
}
