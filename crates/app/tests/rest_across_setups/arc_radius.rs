//! #10285: a 3D Pocket rest pass under Waterline gave a straight step of
//! 1.7 mm as an arc with a radius of 3e14 mm, and the program posted.
//! Provenance: our own part (a 48-sided block with sloping sides) and the
//! parameters of the issue.

use super::*;

use camcraft_app::operation::{OpType, seed_params};

/// Radius 18 at the bottom, 5 on top, 10 high, 48 sides.
fn cone() -> Mesh {
    let ring = |r: f64, z: f64| -> Vec<Point3> {
        (0..48).map(|k| f64::from(k) * std::f64::consts::TAU / 48.0).map(|a| Point3::new(r * a.cos(), r * a.sin(), z)).collect()
    };
    let (a, b) = (ring(18.0, 0.0), ring(5.0, 10.0));
    let (low, top) = (Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, 10.0));
    let mut facets = Vec::new();
    for i in 0..48 {
        let j = (i + 1) % 48;
        facets.push(Triangle::new(a[i], a[j], b[j]));
        facets.push(Triangle::new(a[i], b[j], b[i]));
        facets.push(Triangle::new(b[i], b[j], top));
        facets.push(Triangle::new(a[j], a[i], low));
    }
    Mesh::from_facets(facets)
}

#[test]
fn a_waterline_rest_pass_holds_no_arc_that_no_program_can_state() {
    let world = new_world();
    let mut h = History::default();
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("end mill");
    for (name, diameter) in [("F6", 6.35), ("F3", 3.175)] {
        let tool = camcraft_app::tools::Tool { diameter, shank_d: diameter, flute_len: 12.0, shank_len: 45.0, ..mill.clone() };
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    h.execute(&world, ImportModel::from_mesh("part", cone()));
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let rough = seed_params(OpType::Pocket3D.ordinal());
    let mut rest = rough.clone();
    let OpParams::Pocket3D { strategy, rest_rough, stepover, stock_to_leave, .. } = &mut rest else { panic!("a 3D Pocket") };
    (*strategy, *rest_rough, *stepover, *stock_to_leave) = (PocketStrategy::Waterline, true, 1.5, 0.5);
    for (name, tool, params) in [("Rough", "F6", rough), ("Rest", "F3", rest)] {
        let op = CreateOperation::new(&world, name, tool, SrcRef::Entity("part".into()), params);
        h.execute(&world, op.expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    let path = model::find_by_name(&world, "Rest").and_then(|e| model::toolpath_of(&world, &e)).expect("a rest path").path;
    let radii: Vec<f64> = path.moves.iter().filter_map(|m| m.arc.map(|a| (a.center.x - m.from.x).hypot(a.center.y - m.from.y))).collect();
    let largest = radii.iter().copied().fold(0.0, f64::max);
    assert!(radii.len() > 100, "the pass still turns on arcs: {}", radii.len());
    assert!(largest < 100.0, "the part is 36 mm wide, and an arc has a radius of {largest} mm");
}
