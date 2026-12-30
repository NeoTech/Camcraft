//! #9682, #9765: a built-in chuck on the bar. A chuck that the program
//! closed on the bar is quiet, one closed into the bar is held, and a
//! shape in the place of a chuck is read as it is drawn. A right chuck
//! stays a chuck when its facets come in another order or have the `f32`
//! corners of an STL.
//! Provenance: our own chuck sizes over plain workholding practice
//! (machine-tool handbooks); no vendor material consulted.
//!
//! Gate map (#9034): covers app::fixture_in_work, app::fixture_clash,
//! app::accessory (the `fixture_in_work` gate kind).
//! Lane shape (M4.4): all tests here run in seconds.

mod fixture_in_work_common;

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, CreateSetup, History, ImportModel, InsertAccessory, SetAccessory, SetStock,
};
use camcraft_app::fixture_in_work::judge;
use camcraft_app::geometry::{Point3, Triangle, cube, cylinder, quat_from_euler};
use camcraft_app::operation::SrcRef;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use fixture_in_work_common::*;

/// A bar `d` across and 60 long, turned `deg` about its axis, a round part
/// of `part_d` with 256 sides in it, and chuck `kind` fitted on the bar.
fn chucked(kind: &str, d: f64, part_d: f64, deg: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cylinder(part_d, 60.0, 256)));
    let turn = Location { pos: Point3::ZERO, rot: quat_from_euler(0.0, 0.0, deg.to_radians()) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: d, height: 60.0 }, turn).expect("bar"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(70.0)).expect("create"));
    let mut chuck = Accessory::default_of(kind).expect("kind");
    match &mut chuck {
        Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => c.body_diameter = 400.0,
        Accessory::ColletChuck(c) => (c.nose_diameter, c.body_diameter) = (300.0, 320.0),
        _ => panic!("no chuck"),
    }
    h.execute(&world, InsertAccessory::new(&world, &chuck, Some("Setup1"), AccessoryPlacement::OnStock).expect("fits"));
    (world, h)
}

#[test]
fn a_chuck_that_the_program_closed_on_the_bar_is_quiet() {
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        for d in [40.0, 84.0, 120.0, 200.0] {
            for deg in [0.0, 3.0, 5.625] {
                for part_d in [20.0, d] {
                    let (world, _) = chucked(kind, d, part_d, deg);
                    let found = judge(&world);
                    assert!(
                        found.problems.is_empty() && found.not_judged.is_none(),
                        "{kind} on {d} mm, turned {deg}, part {part_d}: {found:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_chuck_closed_into_the_bar_is_held() {
    // 1.2 mm smaller than the bar: past each facet error of a 120 mm bar.
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        let (world, mut h) = chucked(kind, 120.0, 20.0, 3.0);
        let (name, e) = camcraft_app::fixture::tagged(&world, Some("Setup1")).into_iter().next().expect("chuck");
        let mut tight = camcraft_app::fixture::def_of(&world, &e).and_then(|d| d.accessory).expect("accessory");
        match &mut tight {
            Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => c.grip_diameter = 118.8,
            Accessory::ColletChuck(c) => c.collet_bore = 118.8,
            _ => panic!("no chuck"),
        }
        h.execute(&world, SetAccessory::new(&world, &name, tight).expect("closed"));
        let found = problems(&world);
        assert!(found.len() == 1 && found[0].contains("the stock '"), "{kind}: {found:?}");
    }
}

/// #9682: a project that was saved after an import over a chuck keeps the sizes
/// of the chuck. The shape that is drawn is the steel, not those sizes.
#[test]
fn a_shape_in_the_place_of_a_chuck_is_read_as_it_is_drawn() {
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        let (world, mut h) = chucked(kind, 120.0, 20.0, 3.0);
        let (name, e) = camcraft_app::fixture::tagged(&world, Some("Setup1")).into_iter().next().expect("chuck");
        let at = camcraft_app::model::transform_of(&world, &e).expect("place").pos;
        // A block round the middle of the bar, in the frame of the chuck.
        let block = |x: f64| cube(p(x - 20.0 - at.x, -20.0 - at.y, 20.0 - at.z), p(x + 20.0 - at.x, 20.0 - at.y, 40.0 - at.z));
        let sizes = |world: &World| camcraft_app::fixture::def_of(world, &e).and_then(|d| d.accessory).is_some();
        camcraft_app::model::set_facets(&world, &e, block(0.0).facets);
        assert!(sizes(&world), "{kind}: the old project still has the sizes");
        let found = problems(&world);
        assert!(found.len() == 1 && found[0].contains(&name) && found[0].contains("the stock '"), "{kind}: {found:?}");
        // The same block beside the bar is clear of it.
        camcraft_app::model::set_facets(&world, &e, block(300.0).facets);
        assert_eq!(problems(&world), Vec::<String>::new(), "{kind}");
        // The import of today reads the same, with the sizes or without them.
        h.execute(&world, camcraft_app::commands::UpdateModel::new(&world, &name, block(0.0)).expect("import"));
        assert_eq!(problems(&world), found, "{kind}");
    }
}

/// #9765: each right chuck is quiet as drawn, and quiet again with the same
/// facets as `redraw` gives them.
fn chuck_redrawn(redraw: impl Fn(&[Triangle]) -> Vec<Triangle>) {
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        let (world, _) = chucked(kind, 120.0, 20.0, 3.0);
        let (_, e) = camcraft_app::fixture::tagged(&world, Some("Setup1")).into_iter().next().expect("chuck");
        let made = camcraft_app::model::facets_of(&world, &e).expect("the chuck is drawn");
        assert_eq!(problems(&world), Vec::<String>::new(), "{kind}: as drawn");
        camcraft_app::model::set_facets(&world, &e, redraw(&made).into());
        assert_eq!(problems(&world), Vec::<String>::new(), "{kind}: redrawn");
    }
}

/// #9765: a later change of the drawing of a chuck can put its facets in
/// another order; a saved job with a right chuck still posts.
#[test]
fn a_right_chuck_with_its_facets_in_another_order_is_quiet() {
    chuck_redrawn(|f| f.iter().rev().copied().collect());
}

/// #9765: an STL keeps `f32` corners; a right chuck read from one posts.
#[test]
#[allow(clippy::cast_possible_truncation)]
fn a_right_chuck_with_f32_corners_is_quiet() {
    let single = |q: Point3| Point3::new(f64::from(q.x as f32), f64::from(q.y as f32), f64::from(q.z as f32));
    chuck_redrawn(|f| f.iter().map(|t| Triangle::new(single(t.a), single(t.b), single(t.c))).collect());
}

/// #9765: the floor of the tolerance. A corner that is 3e-5 mm off is an
/// `f32` rounding of 500 mm and is the same chuck; a chuck that is moved or
/// resized by 0.01 mm is not the mesh that its sizes make.
#[test]
fn a_chuck_that_is_moved_or_resized_by_a_hundredth_of_a_mm_is_not_drawn_as_its_sizes() {
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        let chuck = Accessory::default_of(kind).expect("kind");
        let made = chuck.mesh().expect("mesh");
        let shifted = |dx: f64| -> Vec<Triangle> {
            let m = |q: Point3| Point3::new(q.x + dx, q.y, q.z);
            made.iter().map(|t| Triangle::new(m(t.a), m(t.b), m(t.c))).collect()
        };
        assert!(chuck.is_drawn_as(&made), "{kind}: as made");
        assert!(chuck.is_drawn_as(&shifted(3e-5)), "{kind}: 3e-5 mm is the error of an f32 corner");
        assert!(!chuck.is_drawn_as(&shifted(0.01)), "{kind}: moved 0.01 mm");
        let mut wider = chuck.clone();
        match &mut wider {
            Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => c.body_diameter += 0.02,
            Accessory::ColletChuck(c) => c.body_diameter += 0.02,
            _ => panic!("no chuck"),
        }
        assert!(!chuck.is_drawn_as(&wider.mesh().expect("mesh")), "{kind}: resized by 0.01 mm of radius");
    }
}
