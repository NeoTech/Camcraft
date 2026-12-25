//! #9059 (F3): a hole-to-hole rapid beside the block of #9001 that is not
//! parallel to its edge. With 12 mm tools the grid of the program ahead has
//! cells of 0.75 mm, and its last row goes 0.5 mm past the block. The holder is
//! over a well that is cut down, and it passes the corner of the wall between
//! the wells by a part of a millimetre. That is air, and the job must post. The
//! same hop a little nearer goes through the corner, and the post refuses it.
//!
//! Provenance: our own synthetic fixture (a 100 x 40 x 30 block); no vendor
//! material.
//!
//! Gate map (#9059): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;

use super::low_hop_beside_9001::{WELLS, catalog_tool, drill, slot};

/// The findings of the drill whose two holes are at (-30, `y.0`) and
/// (30, `y.1`), its hole-to-hole rapid, and what the post says.
fn run(y: (f64, f64)) -> (Vec<Warning>, usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let shaped = Tool { diameter: 12.0, flute_len: 8.0, shank_d: 12.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    for (name, tool) in [("Mill", catalog_tool("EM-1200-2FL")), ("Drill", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
    let mut params = drill(y.0, 12.0, 6.0);
    if let OpParams::Drill { holes, .. } = &mut params {
        holes[1].xy.y = y.1;
    }
    let wells = WELLS.map(|(name, x, width)| (name, "Mill", SrcRef::Stock, slot(x, width)));
    for (name, tool, src, params) in wells.into_iter().chain([("Drill1", "Drill", SrcRef::Entity("part".into()), params)]) {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    }
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

/// The wall's corner is at X17 Y20. The trace is 10.13 mm from it, and 9.95 mm
/// from the edge of the block over the well at X30.
#[test]
fn a_holder_that_passes_the_corner_of_the_wall_by_less_than_a_cell_posts() {
    let (warns, _, posted) = run((30.78, 29.95));
    assert_eq!(warns, vec![]);
    assert!(posted.is_ok(), "{posted:?}");
}

/// 0.2 mm nearer the holder is in the corner.
#[test]
fn a_holder_in_the_corner_of_the_wall_holds_the_post() {
    let (warns, link, posted) = run((30.58, 29.75));
    assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }]);
    let refusal = posted.expect_err("the holder goes through the corner");
    assert!(refusal.contains(&format!("shank/holder at move {link}")), "{refusal}");
}
