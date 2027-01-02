//! #10512: Plasma Profile with an outline and its hole in two DXF drawings.
//! Provenance: our own tests over public ASCII DXF group codes and CamCraft commands.

use super::dxf_sketch::{stock_plasma_op, TORCH};
use camcraft_app::cl::ContourRole;
use camcraft_app::commands::{
    AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, LoadMachine, SelectPost, SetStock,
};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::torch_tool;
use camcraft_app::world::new_world;

fn dxf(entities: &str) -> String {
    format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

#[test]
fn plasma_two_drawings_plate_and_hole_cuts_hole_inside_first() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 1300PL").expect("mounts"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot Plasma".into())).expect("post"));
    h.execute(&world, AddTool::new(&world, TORCH, torch_tool(1.5)).expect("torch"));
    let stock = StockShape::Box { dx: 200.0, dy: 150.0, dz: 6.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));

    let plate = dxf("0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n10\n20\n10\n10\n90\n20\n10\n10\n90\n20\n90\n10\n10\n20\n90\n");
    let bores = dxf("0\nCIRCLE\n8\nholes\n10\n50\n20\n50\n40\n10\n");
    h.execute(&world, ImportDxf::from_bytes(&world, None, "plate.dxf", plate.as_bytes(), &DxfOptions::default()).expect("plate"));
    h.execute(&world, ImportDxf::from_bytes(&world, None, "bores.dxf", bores.as_bytes(), &DxfOptions::default()).expect("bores"));

    let src = SrcRef::Selection(vec![
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer("cut".into()) },
        GeoSel { entity: "bores".into(), feature: FeatureSel::SketchLayer("holes".into()) },
    ]);
    h.execute(&world, CreateOperation::new(&world, "Plasma1", TORCH, src, OpParams::PlasmaProfile(stock_plasma_op())).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Plasma1").expect("generates"));

    let op = model::find_by_name(&world, "Plasma1").expect("op");
    let path = model::toolpath_of(&world, &op).expect("toolpath").path;
    let rec = path.plasma.as_ref().expect("plasma record");
    assert_eq!(rec.torches.len(), 2, "{:?}", rec.torches);
    let inner = rec.torches.iter().find(|c| c.role == ContourRole::Inner);
    let outer = rec.torches.iter().find(|c| c.role == ContourRole::Outer);
    assert!(inner.is_some() && outer.is_some(), "expected one Inner hole and one Outer plate, got {:?}", rec.torches);
    assert_eq!(rec.torches[0].role, ContourRole::Inner, "hole must be cut before outer plate: {:?}", rec.torches);
}
