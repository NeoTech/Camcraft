//! #8172: an open edge of a part takes an undersize wall. The tool rides
//! one radius less the allowance off the edge, on its air side, and the
//! clearance law reads the part's wall moved by that allowance: the asked
//! undersize is not a cut into the part, and the program posts clean.
//!
//! Gate map (#8172): covers app::operation (contour_sketch_open, generate)
//! and motion::machining2d (contour_run_side).
//! Provenance: our own block fixture; a negative wall allowance of
//! published CAM practice. No vendor material consulted.

use super::*;

#[test]
fn an_open_edge_of_a_part_takes_an_undersize_wall_on_its_air_side() {
    let leave = -0.05;
    let world = block_world();
    let mut h = History::default();
    let mut params = contour(10.0, 0.0, Side::Auto);
    if let OpParams::Contour { stock_to_leave, .. } = &mut params {
        *stock_to_leave = leave;
    }
    let create = CreateOperation::new(&world, "C1", TOOL, SrcRef::Selection(pick("part", north(&world))), params);
    h.execute(&world, create.expect("an undersize wall on a part edge is made"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    let c = model::toolpath_of(&world, &e).expect("a toolpath");
    let f: Vec<Point3> = feeds(&c.path).into_iter().filter(|p| p.z < 10.0 - EPS).collect();
    assert!(!f.is_empty(), "the edge is cut: {:?}", c.path.notes);
    assert!(f.iter().all(|p| (p.y - (20.0 + R + leave)).abs() < EPS), "the radius less 0.05 north of the edge: {f:?}");
    assert!(c.warnings.is_empty(), "the undersize is not a gouge: {:?}", c.warnings);
    assert!(posting::post_setup_unwritten(&world).is_ok(), "the program posts: {:?}", posting::post_setup_unwritten(&world).err());
}
