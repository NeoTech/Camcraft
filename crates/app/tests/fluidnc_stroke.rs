//! #10292: the generic 3040 router states the length of each slide. With the
//! work zero in the middle of the board every position of a sign twice as wide
//! as the router is inside the `-300..300` band, so only the span refuses it.
//!
//! Gate map: covers app::machine (check_ops), post::machine (span).
//! Provenance: our own job; the sizes are the typical values that
//! `assets/machines/fluidnc-3040.mch` names in its description.

use camcraft_app::commands::{
    AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, LoadMachine, SetStock, SetWcsOrigin,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3};
use camcraft_app::machine::{self, MachineCheck, check_document};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const NAME: &str = "3040 router (FluidNC)";
const TOOL: &str = "EM-0600-4FL";

/// A 2D Contour outside a `width` x 80 mm DXF rectangle whose left edge is at
/// `left`; the work zero is at X0 Y0, on the top of the stock.
fn sign_on_the_3040(left: f64, width: f64, case: &str) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, NAME).expect("the built-in 3040"));
    let at = |x: f64, z: f64| Location { pos: Point3::new(x, 0.0, z), rot: IDENTITY_Q };
    // The drawing is placed from the stock origin, so the stock stands at X0 and covers it.
    let dx = 2.0 * left.abs().max((left + width).abs()) + 20.0;
    let stock = StockShape::Box { dx, dy: 100.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, at(0.0, 0.0)).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let right = left + width;
    let corners = [(left, -40.0), (right, -40.0), (right, 40.0), (left, 40.0)];
    let mut dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n".to_owned();
    for (x, y) in corners {
        dxf += &format!("10\n{x}\n20\n{y}\n");
    }
    dxf += "0\nENDSEC\n0\nEOF\n";
    let path = std::env::temp_dir().join(format!("camcraft_3040_{case}_{}.dxf", std::process::id()));
    std::fs::write(&path, dxf).expect("write the drawing");
    let import = ImportDxf::new(&world, None, &path, &DxfOptions::default());
    let _ = std::fs::remove_file(&path);
    h.execute(&world, import.expect("import"));
    let mut params = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut params {
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
        *retract_z = Height::of(HeightReference::TopOfStock, 5.0);
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -3.0);
        *stepdown = 3.0;
    }
    let sketch = format!("camcraft_3040_{case}_{}", std::process::id());
    let picks = vec![GeoSel { entity: sketch, feature: FeatureSel::SketchLayer("cut".into()) }];
    h.execute(&world, CreateOperation::new(&world, "Outline", TOOL, SrcRef::Selection(picks), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Outline").expect("generate"));
    // A box stock stands from Z0 to its height.
    h.execute(&world, SetWcsOrigin::new(&world, at(0.0, 20.0)).expect("wcs"));
    world
}

fn checked(world: &World) -> MachineCheck {
    let (_, m) = machine::of(world);
    check_document(world, &m.expect("the 3040 is mounted")).expect("checks")
}

#[test]
fn the_3040_states_the_length_of_each_slide() {
    let world = new_world();
    History::default().execute(&world, LoadMachine::builtin(&world, NAME).expect("the built-in 3040"));
    let (_, m) = machine::of(&world);
    let m = m.expect("mounted");
    let axis = |n: &str| m.axes.iter().find(|a| a.name == n).expect("axis");
    assert_eq!((axis("X").stroke, axis("Y").stroke, axis("Z").stroke), (Some(300.0), Some(400.0), Some(70.0)));
}

#[test]
fn a_sign_wider_than_the_x_slide_with_the_zero_in_the_middle_is_refused_and_never_posts() {
    let world = sign_on_the_3040(-285.0, 570.0, "wide");
    let c = checked(&world);
    assert!(
        c.problems.iter().any(|p| p.contains("the program spans 581.") && p.contains(" in X") && p.contains("the slide is 300.000 mm long")),
        "{:?} {:?}",
        c.problems,
        c.notes
    );
    assert!(!c.problems.iter().any(|p| p.contains("the stroke is")), "no position is outside the band: {:?}", c.problems);
    let report = posting::verification_report(&world);
    assert!(report.problems.iter().any(|p| p.contains("the slide is 300.000 mm long")), "{:?}", report.problems);
    let path = std::env::temp_dir().join(format!("camcraft_3040_span_{}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &path);
    let _ = std::fs::remove_file(&path);
    assert!(posted.is_err(), "a span past the slide never posts");
}

#[test]
fn a_sign_that_fits_passes_with_the_zero_at_a_corner_and_in_the_middle() {
    for (left, case) in [(0.0, "corner"), (-140.0, "middle")] {
        let world = sign_on_the_3040(left, 280.0, case);
        let c = checked(&world);
        assert!(c.problems.is_empty(), "{case}: {:?}", c.problems);
        assert!(c.notes.iter().any(|n| n.contains(" X spans 291.") && n.contains("300.000 mm slide")), "{case}: {:?}", c.notes);
    }
}
