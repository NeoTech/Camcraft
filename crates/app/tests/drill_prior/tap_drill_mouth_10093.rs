//! #10093: cored stock with stock as source, shallow lead-ins (1.5-2.5 deg),
//! large mouth fillets (6-8 mm), and a shoulder at 3.31 beside that fillet.
//!
//! Provenance: ISO 724 M8 x 1.25 (`R_M8 = 3.3235`); our own fixtures.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, ImportModel, SetStock, SetStockSourceOnly};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::tap_drill_each_hole_9909::{By, Threaded, assert_posts, assert_refused, block, blocking, generate, job, one, straight, tap};
use crate::thread_support::{DRILL, DRILL_FLOOR, FLOOR, R_M8, TOP, bare_world_of, drill, tap_drill};

fn mouth_fillet(radius: f64, chords: u16) -> Vec<(f64, f64)> {
    let mut pts: Vec<(f64, f64)> = (0..=chords)
        .map(|k| (90.0 * (1.0 - f64::from(k) / f64::from(chords))).to_radians())
        .map(|a| (R_M8 + radius * (1.0 - a.cos()), TOP - radius + radius * a.sin()))
        .collect();
    pts.push((R_M8, DRILL_FLOOR));
    pts
}

#[test]
fn a_cored_stock_with_stock_as_source_posts() {
    for core_r in [2.5, 3.36] {
        let part = block([0.0, 0.0], 18.0, &straight(R_M8), 96);
        let cored_stock = block([0.0, 0.0], 20.0, &straight(core_r), 96);
        let (world, mut h) = bare_world_of(Mesh::from_facets(part), &[]);
        h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(cored_stock)));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock"));
        h.execute(&world, AddTool::new(&world, DRILL, tap_drill(6.8)).expect("drill"));
        h.execute(&world, AddTool::new(&world, "TAP0", tap(8.0, 1.25)).expect("tap"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        let d_params = drill(3.4, DRILL_FLOOR);
        let mut t_params = drill(R_M8, FLOOR);
        if let OpParams::Drill { cycle, .. } = &mut t_params {
            *cycle = CycleChoice::Tap;
        }
        h.execute(&world, CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Stock, d_params).expect("Drill1"));
        h.execute(&world, CreateOperation::new(&world, "Thread0", "TAP0", SrcRef::Stock, t_params).expect("Thread0"));
        generate(&world, &mut h, "Drill1");
        generate(&world, &mut h, "Thread0");
        let e = model::find_by_name(&world, "Drill1").expect("Drill1");
        let (op, path) = (model::operation_of(&world, &e).expect("op"), model::toolpath_of(&world, &e).expect("path").path);
        assert_eq!(camcraft_app::operation::kept_rejudge::moved_part_problem(&world, "Drill1", &op, &path), None, "core_r {core_r}");
        assert_posts(&world, &format!("cored stock r={core_r} with stock as source"));
    }
}

#[test]
fn a_shallow_lead_in_and_a_large_fillet_at_the_mouth_post() {
    let lead = |deg: f64| vec![(R_M8 + deg.to_radians().tan(), TOP), (R_M8, TOP - 1.0), (R_M8, DRILL_FLOOR)];
    for (what, profile) in [
        ("a 1.5 degree lead-in", lead(1.5)),
        ("a 2.0 degree lead-in", lead(2.0)),
        ("a 2.5 degree lead-in", lead(2.5)),
        ("a fillet of 6 mm, 18 chords", mouth_fillet(6.0, 18)),
        ("a fillet of 8 mm, 18 chords", mouth_fillet(8.0, 18)),
    ] {
        assert_posts(&one(&profile, By::Tap(8.0, 1.25), 6.8, DRILL_FLOOR), what);
    }
}

#[test]
fn a_shoulder_beside_an_8mm_fillet_is_refused() {
    let mouth = TOP - 8.0;
    let shoulder = camcraft_app::accessory::mesh::cuboid(Point3::new(3.31, -8.0, mouth - 1.0), Point3::new(12.0, 8.0, TOP));
    let mut part: Vec<Triangle> = block([0.0, 0.0], 18.0, &mouth_fillet(8.0, 18), 96);
    part.extend(shoulder);
    for drill_d in [6.8, 6.9] {
        let world = job(part.clone(), &[Threaded { at: [0.0, 0.0], by: By::Tap(8.0, 1.25) }], drill_d, DRILL_FLOOR).0;
        let what = format!("shoulder at 3.31 beside 8 mm fillet, drill {drill_d}");
        assert_refused(&world, &what);
        assert!(blocking(&world, "Drill1") > 0, "{what}: the drill's own verdict");
    }
}

#[test]
fn a_drafted_bore_above_a_short_cone_is_refused_by_the_drill() {
    // The cone leaves the D1 wall, and a bore of radius 3.36 with a small
    // draft goes on above it: the drill cuts 0.04 or 0.09 mm from that bore.
    for draft in [0.01_f64, 0.25] {
        let low = TOP - 4.0;
        let profile = vec![(3.36 + (TOP - low) * draft.to_radians().tan(), TOP), (3.36, low), (R_M8, low - 0.8), (R_M8, DRILL_FLOOR)];
        for drill_d in [6.8, 6.9] {
            let world = one(&profile, By::Tap(8.0, 1.25), drill_d, DRILL_FLOOR);
            let what = format!("draft {draft}, drill {drill_d}");
            assert_refused(&world, &what);
            assert!(blocking(&world, "Drill1") > 0, "{what}: the drill's own verdict");
        }
    }
}
