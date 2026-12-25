//! #9059: the job of #9001 with a boring bar. Two bores in front of a block,
//! each before a well that is open at the block's edge. The hole-to-hole rapid
//! rides at Z12, and the holder (diameter 20, from 12 mm over the tip) goes 4 mm
//! into the wall between the wells. A bar with a nose radius must be refused as
//! the same bar with none is, and a hop over the block must post.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a 100 x 40 x 30
//! block); no vendor material.
//!
//! Gate map (#9059): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;

use super::low_hop_beside_9001::{HOLDER, WELLS, catalog_tool, drill, slot};

/// The findings of the bore, its hole-to-hole rapid, and what the post says.
fn run(nose_radius: f64, hop: f64) -> (Vec<Warning>, usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let (shank_d, shank_len, holder_d) = HOLDER;
    let bar = Tool { diameter: 10.0, nose_radius, flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("BR-1000") };
    for (name, tool) in [("Mill", catalog_tool("EM-0600-4FL")), ("Bar", bar)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
    let mut bore = drill(26.0, hop, 5.0);
    if let OpParams::Drill { cycle, .. } = &mut bore {
        *cycle = CycleChoice::Bore;
    }
    let wells = WELLS.map(|(name, x, width)| (name, "Mill", SrcRef::Stock, slot(x, width)));
    for (name, tool, src, params) in wells.into_iter().chain([("Bore1", "Bar", SrcRef::Entity("part".into()), bore)]) {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    }
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Bore1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    let m = &tp.path.moves[link];
    assert_eq!(m.from.z.min(m.to.z), hop, "the hop rides at Retract");
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

/// 0.4 mm is the nose of the catalog's bar.
#[test]
fn the_holder_of_a_boring_bar_through_the_block_holds_the_post() {
    for nose in [0.4, 0.0] {
        let (warns, link, posted) = run(nose, 12.0);
        assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }], "nose {nose}");
        let refusal = posted.expect_err("the holder goes through the wall");
        assert!(refusal.contains(&format!("shank/holder at move {link}")), "nose {nose}: {refusal}");
    }
}

#[test]
fn a_boring_bar_that_hops_over_the_block_posts() {
    let (warns, _, posted) = run(0.4, 31.0);
    assert_eq!(warns, vec![]);
    assert!(posted.is_ok(), "{posted:?}");
}
