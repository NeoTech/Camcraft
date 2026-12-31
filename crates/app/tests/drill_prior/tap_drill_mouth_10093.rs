//! #10093: the mouth of a hole that a paired tap drill cuts. A shoulder beside
//! it is refused, also with a draft and in a second model. A lead-in that goes
//! round the axis is part of the hole, and so is a fillet.
//!
//! Provenance: ISO 724 M8 x 1.25 (`R_M8 = 3.3235`); our own fixtures.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, History, ImportModel, SetStock, SetStockSourceOnly};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::tap_drill_each_hole_9909::{By, Threaded, assert_posts, assert_refused, block, blocking, generate, job, one, straight, tap, verdict};
use crate::thread_support::{DRILL, DRILL_FLOOR, FLOOR, R_M8, TOP, bare_world_of, drill, tap_drill};

fn mouth_fillet(radius: f64, chords: u16) -> Vec<(f64, f64)> {
    let mut pts: Vec<(f64, f64)> = (0..=chords)
        .map(|k| (90.0 * (1.0 - f64::from(k) / f64::from(chords))).to_radians())
        .map(|a| (R_M8 + radius * (1.0 - a.cos()), TOP - radius + radius * a.sin()))
        .collect();
    pts.push((R_M8, DRILL_FLOOR));
    pts
}

/// The drill and its tap with the raw stock as the source: the stock is the
/// model `blank`, and the part and `more` stand in it. Both start `over` the
/// part.
fn from_stock(part: Vec<Triangle>, (blank, over): (Vec<Triangle>, f64), more: Option<Vec<Triangle>>, drill_d: f64) -> World {
    let (world, mut h) = bare_world_of(Mesh::from_facets(part), &[]);
    h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(blank)));
    if let Some(more) = more {
        h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(more)));
    }
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock"));
    h.execute(&world, AddTool::new(&world, DRILL, tap_drill(drill_d)).expect("drill"));
    h.execute(&world, AddTool::new(&world, "TAP0", tap(8.0, 1.25)).expect("tap"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let from_top = |radius: f64, floor: f64, by: CycleChoice| {
        let mut params = drill(radius, floor);
        if let OpParams::Drill { cycle, top_z, holes, .. } = &mut params {
            (*cycle, *top_z) = (by, Height::fixed(TOP + over));
            holes[0].entry_z = TOP + over;
        }
        params
    };
    h.execute(&world, CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Stock, from_top(0.5 * drill_d, DRILL_FLOOR, CycleChoice::Drill)).expect("Drill1"));
    h.execute(&world, CreateOperation::new(&world, "Thread0", "TAP0", SrcRef::Stock, from_top(R_M8, FLOOR, CycleChoice::Tap)).expect("Thread0"));
    generate(&world, &mut h, "Drill1");
    generate(&world, &mut h, "Thread0");
    world
}

fn later_check(world: &World) -> Option<String> {
    let e = model::find_by_name(world, "Drill1").expect("Drill1");
    let (op, path) = (model::operation_of(world, &e).expect("op"), model::toolpath_of(world, &e).expect("path").path);
    camcraft_app::operation::kept_rejudge::moved_part_problem(world, "Drill1", &op, &path).map(|p| format!("{p:?}"))
}

/// `facets`, `by` higher.
fn raised(facets: Vec<Triangle>, by: f64) -> Vec<Triangle> {
    let up = |p: Point3| Point3::new(p.x, p.y, p.z + by);
    facets.into_iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))).collect()
}

/// A round plate from `z0` to `z1` with a through hole at D1.
fn plate(z0: f64, z1: f64) -> Vec<Triangle> {
    let line = [(R_M8, z0), (12.0, z0), (12.0, z1), (R_M8, z1), (R_M8, z0)];
    let p = |(r, z): (f64, f64), k: u32| {
        let a = std::f64::consts::TAU * f64::from(k % 96) / 96.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let quad = |k: u32, w: &[(f64, f64)]| {
        let (a, b, c, d) = (p(w[0], k), p(w[0], k + 1), p(w[1], k + 1), p(w[1], k));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    (0..96).flat_map(|k| line.windows(2).flat_map(move |w| quad(k, w))).collect()
}

#[test]
fn a_cored_stock_with_stock_as_source_posts() {
    // Level with the part, and 1 mm higher: its wall then rises over the mouth.
    for (core_r, over) in [(2.5, 0.0), (3.0, 0.0), (2.5, 1.0), (3.0, 1.0)] {
        let part = block([0.0, 0.0], 18.0, &straight(R_M8), 96);
        let world = from_stock(part, (raised(block([0.0, 0.0], 20.0, &straight(core_r), 96), over), over), None, 6.8);
        assert_eq!(later_check(&world), None, "core_r {core_r}, {over} over the part");
        assert_eq!(blocking(&world, "Drill1"), 0, "core_r {core_r}, {over} over the part");
        assert_posts(&world, &format!("cored stock r={core_r}, {over} over the part, with stock as source"));
    }
}

#[test]
fn a_plate_beside_the_part_in_the_stock_never_frees_a_shoulder() {
    // Both stand in the stock: one list of facets with two bodies.
    let plate = || plate(TOP + 0.5, TOP + 4.5);
    let blank = || (camcraft_app::accessory::mesh::cuboid(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, TOP + 4.5)), 4.5);
    let held = from_stock([recessed(0.5), shoulder(3.361, 0.5)].concat(), blank(), Some(plate()), 6.9);
    assert!(blocking(&held, "Drill1") > 0, "the drill's own verdict");
    let free = from_stock([recessed(0.5), shoulder(3.5, 0.5)].concat(), blank(), Some(plate()), 6.9);
    assert_eq!(blocking(&free, "Drill1"), 0, "a shoulder that the drill does not touch");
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

/// A hole at D1 whose mouth is `rise` under the top, in a wide recess.
fn recessed(rise: f64) -> Vec<Triangle> {
    let mouth = TOP - rise;
    block([0.0, 0.0], 18.0, &[(17.0, TOP), (17.0, mouth), (R_M8, mouth), (R_M8, DRILL_FLOOR)], 96)
}

/// A block in that recess, whose straight wall stands at `near`.
fn shoulder(near: f64, rise: f64) -> Vec<Triangle> {
    camcraft_app::accessory::mesh::cuboid(Point3::new(near, -8.0, TOP - rise - 1.0), Point3::new(12.0, 8.0, TOP))
}

fn m8(part: Vec<Triangle>, drill_d: f64) -> (World, History) {
    job(part, &[Threaded { at: [0.0, 0.0], by: By::Tap(8.0, 1.25) }], drill_d, DRILL_FLOOR)
}

#[test]
fn a_shoulder_beside_the_mouth_that_the_drill_cuts_is_refused() {
    // The credit starts at 3.3175 for the 6.9 drill and at 3.2675 for the 6.8.
    for (near, rise, drill_d, held) in
        [(3.310, 0.5, 6.9, true), (3.315, 0.5, 6.9, true), (3.328, 0.5, 6.9, true), (3.361, 1.125, 6.9, true), (3.26, 0.5, 6.8, true), (3.5, 0.5, 6.9, false)]
    {
        let world = m8([recessed(rise), shoulder(near, rise)].concat(), drill_d).0;
        let what = format!("a shoulder at {near}, {rise} high, drill {drill_d}");
        if held { assert_refused(&world, &what) } else { assert_posts(&world, &what) }
        assert_eq!(blocking(&world, "Drill1") > 0, held, "{what}: the drill's own verdict");
    }
}

#[test]
fn a_shoulder_in_a_second_model_blocks_the_drill() {
    for (near, rise) in [(3.328, 0.5), (3.361, 1.125)] {
        let (world, mut h) = m8(recessed(rise), 6.9);
        h.execute(&world, ImportModel::from_mesh("shoulder", Mesh::from_facets(shoulder(near, rise))));
        let e = model::find_by_name(&world, "Drill1").expect("Drill1");
        let (op, path) = (model::operation_of(&world, &e).expect("op"), model::toolpath_of(&world, &e).expect("path").path);
        assert!(camcraft_app::operation::kept_rejudge::moved_part_problem(&world, "Drill1", &op, &path).is_some(), "the later check at {near}");
        generate(&world, &mut h, "Drill1");
        assert!(blocking(&world, "Drill1") > 0, "a shoulder at {near}, {rise} high, as a second model");
    }
}

#[test]
fn a_second_plate_with_its_own_hole_never_frees_a_shoulder() {
    // The plate over the part has a hole at D1, higher than the shoulder.
    let up = |t: Triangle| {
        let at = |p: Point3| Point3::new(p.x, p.y, p.z + TOP + 0.5);
        Triangle::new(at(t.a), at(t.b), at(t.c))
    };
    let plate: Vec<Triangle> = block([0.0, 0.0], 12.0, &[(R_M8, TOP), (R_M8, 0.0)], 96).into_iter().map(up).collect();
    let (world, mut h) = m8([recessed(0.5), shoulder(3.361, 0.5)].concat(), 6.9);
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(plate)));
    generate(&world, &mut h, "Drill1");
    assert!(blocking(&world, "Drill1") > 0);
}

#[test]
fn a_shoulder_on_one_side_with_a_draft_is_no_lead_in() {
    // Review 6567586921: it starts at D1 at the mouth and leans 2.0 to 2.8
    // degrees. The 6.9 drill cuts it by up to 0.12 mm.
    let rise = 1.2;
    for degrees in [2.0_f64, 2.4, 2.8] {
        let lean = degrees.to_radians().tan();
        let set_back = |p: Point3| if p.x < 6.0 { Point3::new(R_M8 + (p.z - TOP + rise).max(0.0) * lean, p.y, p.z.max(TOP - rise)) } else { p };
        let side = shoulder(R_M8, rise).into_iter().map(|t| Triangle::new(set_back(t.a), set_back(t.b), set_back(t.c)));
        let world = m8(recessed(rise).into_iter().chain(side).collect(), 6.9).0;
        assert!(blocking(&world, "Drill1") > 0, "{degrees} degrees: the drill's own verdict");
        assert!(!verdict(&world).0.is_empty(), "{degrees} degrees: the post");
        // The same draft round the axis is a lead-in.
        let round = [(R_M8 + rise * lean, TOP), (R_M8, TOP - rise), (R_M8, DRILL_FLOOR)];
        assert_posts(&one(&round, By::Tap(8.0, 1.25), 6.9, DRILL_FLOOR), &format!("a lead-in of {degrees} degrees"));
    }
}

#[test]
fn a_steep_lead_in_and_a_fillet_at_the_mouth_post() {
    let lead_in = vec![(R_M8 + 0.5, TOP), (R_M8, TOP - 1.374), (R_M8, DRILL_FLOOR)];
    for (what, profile) in [("a 40 degree lead-in", lead_in), ("a fillet of 1 mm", mouth_fillet(1.0, 24))] {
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

#[test]
fn a_hole_at_d1_that_opens_into_a_room_or_a_relief_posts() {
    let floor = 3.0;
    for (what, wide) in [("a flange over a cavity", 10.0), ("a relief under the thread", R_M8 + 0.4)] {
        let profile = [(R_M8, TOP), (R_M8, 10.0), (wide, 10.0), (wide, floor)];
        for by in [By::Tap(8.0, 1.25), By::Mill(R_M8)] {
            assert_posts(&one(&profile, by, 6.8, 5.5), &format!("{what}, {by:?}"));
        }
        // Into the floor of the room it is a gouge as before.
        assert_refused(&one(&profile, By::Tap(8.0, 1.25), 6.8, floor - 1.0), what);
    }
}

/// A prism of 16 mm along Y about the outline `line`, (x, z) pairs.
fn prism(line: &[(f64, f64)]) -> Vec<Triangle> {
    let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    let next = || line.iter().zip(line.iter().cycle().skip(1));
    let sides = next().flat_map(|(a, b)| {
        [Triangle::new(p(*a, -8.0), p(*b, -8.0), p(*b, 8.0)), Triangle::new(p(*a, -8.0), p(*b, 8.0), p(*a, 8.0))]
    });
    let ends = line[1..].windows(2).flat_map(|w| {
        [Triangle::new(p(line[0], -8.0), p(w[1], -8.0), p(w[0], -8.0)), Triangle::new(p(line[0], 8.0), p(w[0], 8.0), p(w[1], 8.0))]
    });
    sides.chain(ends).collect()
}

#[test]
fn a_leaning_face_beside_a_slim_lead_in_is_refused() {
    // Review 6571600403: a face of 45 degrees is no floor of the hole, in a
    // second model and as a ridge of the part under the thread. `main` holds
    // each of these drills; the cut is 0.04 to 0.08 mm.
    for (major, pitch, drill_d, degrees, high, near) in
        [(12.0, 1.75, 10.2, 2.6_f64, 1.2, 5.056), (12.0, 1.75, 10.28, 2.8, 1.7, 5.056), (10.0, 1.5, 8.5, 2.6, 1.3, 4.191), (6.0, 1.0, 5.0, 2.6, 0.9, 2.462)]
    {
        let (d1, floor) = (0.5 * major - 0.54125 * pitch, TOP - 1.0);
        // A lead-in in a recess 1 mm deep, and a relief under the thread.
        let part = || {
            let lead = d1 + high * degrees.to_radians().tan();
            block([0.0, 0.0], 18.0, &[(17.0, TOP), (17.0, floor), (lead, floor), (d1, floor - high), (d1, 10.0), (d1 + 0.6, 10.0), (d1 + 0.6, 3.0)], 96)
        };
        let made = |part: Vec<Triangle>, second: Option<Vec<Triangle>>| {
            let (world, mut h) = job(part, &[Threaded { at: [0.0, 0.0], by: By::Tap(major, pitch) }], drill_d, DRILL_FLOOR);
            if let Some(second) = second {
                h.execute(&world, ImportModel::from_mesh("face", Mesh::from_facets(second)));
                generate(&world, &mut h, "Drill1");
            }
            (blocking(&world, "Drill1"), later_check(&world))
        };
        let what = format!("M{major}, drill {drill_d}");
        assert_eq!(made(part(), None), (0, None), "{what}: the lead-in alone");
        let toe = prism(&[(near, floor), (12.0, floor), (12.0, TOP), (near + 1.0, TOP)]);
        let nose = prism(&[(near + 1.0, floor), (12.0, floor), (12.0, TOP), (near, TOP)]);
        let ridge = || prism(&[(near, 8.6), (near + 1.0, 7.6), (near + 1.0, 9.6)]);
        for (kind, second) in [("toe down", toe), ("nose up", nose), ("a ridge", ridge())] {
            let (warnings, later) = made(part(), Some(second));
            assert!(warnings > 0 && later.is_some(), "{what}: {kind} in a second model: {warnings}, {later:?}");
        }
        assert!(made([part(), ridge()].concat(), None).0 > 0, "{what}: a ridge of the part");
    }
}
