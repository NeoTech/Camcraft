//! #10512: DXF side Auto with an outline and its holes in two drawings of one operation.
//! Provenance: our own tests over public ASCII DXF group codes and CamCraft commands.

use super::*;
use camcraft_app::cl::Toolpath;
use camcraft_app::commands::MoveSketch;

fn dxf_wrap(entities: &str) -> String {
    format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

fn rect_ent(layer: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> String {
    format!(
        "0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x0}\n20\n{y0}\n10\n{x1}\n20\n{y0}\n10\n{x1}\n20\n{y1}\n10\n{x0}\n20\n{y1}\n"
    )
}

fn circle_ent(layer: &str, cx: f64, cy: f64, r: f64) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{cx}\n20\n{cy}\n40\n{r}\n")
}

fn world_with(drawings: &[(&str, String)]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let shape = StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 };
    run(&world, &mut h, SetStock::new(&world, shape, Location::default()), "stock");
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    tool.rpm = 6000.0;
    run(&world, &mut h, AddTool::new(&world, TOOL, tool), "tool");
    for (name, body) in drawings {
        run(&world, &mut h, ImportDxf::from_bytes(&world, None, &format!("{name}.dxf"), body.as_bytes(), &DxfOptions::default()), name);
    }
    (world, h)
}

fn chamfer_tool(world: &World, h: &mut History, name: &str) {
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "CM-0600-90").map(|(_, t)| t).expect("CM-0600-90");
    tool.rpm = 6000.0;
    run(world, h, AddTool::new(world, name, tool), "chamfer tool");
}

fn layer_pick(entity: &str, layer: &str) -> GeoSel {
    GeoSel { entity: entity.into(), feature: FeatureSel::SketchLayer(layer.into()) }
}

fn chain_pick(world: &World, entity: &str, layer: &str) -> GeoSel {
    let (_, sk) = sketch::find(world, entity).expect("sketch");
    let id = sk.data.chains().by_layer(layer)[0].id();
    GeoSel { entity: entity.into(), feature: FeatureSel::SketchChain(id) }
}

fn hole_radii(path: &Toolpath, cx: f64, cy: f64, max_r: f64) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < 10.0) {
        for (_, b) in m.segments3(0.005) {
            let r = (b.x - cx).hypot(b.y - cy);
            if r <= max_r {
                lo = lo.min(r);
                hi = hi.max(r);
            }
        }
    }
    (lo, hi)
}

fn rect_outer_span(path: &Toolpath, lo_x: f64, hi_x: f64) -> (f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < 10.0) {
        for (_, b) in m.segments3(0.005) {
            if b.x >= lo_x - 5.0 && b.x <= hi_x + 5.0 && (b.x < lo_x + 2.0 || b.x > hi_x - 2.0) {
                min_x = min_x.min(b.x);
                max_x = max_x.max(b.x);
            }
        }
    }
    (min_x, max_x)
}

fn contour_auto() -> OpParams {
    let mut p = stock_contour_params();
    if let OpParams::Contour { side, .. } = &mut p {
        *side = Side::Auto;
    }
    p
}

fn chamfer_auto() -> OpParams {
    let mut p = operation::seed_params(OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D { clearance_z, retract_z, top_z, side, width, minimum_cone_radius, .. } = &mut p {
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
        *retract_z = Some(Height::of(HeightReference::TopOfStock, 5.0));
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *side = Side::Auto;
        *width = 0.5;
        *minimum_cone_radius = 1.0;
    }
    p
}

fn run_op(world: &World, h: &mut History, tool: &str, src: SrcRef, params: OpParams) -> Result<Toolpath, String> {
    run(world, h, CreateOperation::new(world, "Op1", tool, src, params), "create op");
    let cmd = GenerateOperation::new(world, "Op1").map_err(|e| e.to_string())?;
    h.execute(world, cmd);
    let op = model::find_by_name(world, "Op1").expect("op");
    Ok(model::toolpath_of(world, &op).expect("toolpath").path)
}

#[test]
fn two_drawings_plate_and_hole_contour_auto_cuts_hole_inside() {
    let plate = dxf_wrap(&rect_ent("cut", 10.0, 10.0, 90.0, 90.0));
    let bores = dxf_wrap(&circle_ent("holes", 50.0, 50.0, 10.0));
    let (world, mut h) = world_with(&[("plate", plate), ("bores", bores)]);
    let src = SrcRef::Selection(vec![layer_pick("plate", "cut"), layer_pick("bores", "holes")]);

    let infos = operation::sketch_chain_infos(&world, &src);
    assert_eq!(infos.len(), 2);
    let bore_info = infos.iter().find(|i| i.entity == "bores").expect("bore info");
    let plate_info = infos.iter().find(|i| i.entity == "plate").expect("plate info");
    assert_eq!(plate_info.auto_side, Some(Side::Outside), "plate stays outside");
    assert_eq!(bore_info.auto_side, Some(Side::Inside), "hole inside plate from another drawing must be Inside");

    let path = run_op(&world, &mut h, TOOL, src, contour_auto()).expect("generates");
    let (lo, hi) = hole_radii(&path, 50.0, 50.0, 15.0);
    assert!(
        (lo - 8.0).abs() < 0.05 && (hi - 8.0).abs() < 0.05,
        "hole R10 with 4 mm tool must be cut inside at R8, got [{lo:.3}, {hi:.3}]"
    );
    let (min_x, max_x) = rect_outer_span(&path, 10.0, 90.0);
    assert!(
        (min_x - 8.0).abs() < 0.05 && (max_x - 92.0).abs() < 0.05,
        "plate X10..90 with 4 mm tool must be cut outside at [8, 92], got [{min_x:.3}, {max_x:.3}]"
    );
}

#[test]
fn two_drawings_plate_and_hole_chamfer_auto_cuts_hole_inside() {
    let plate = dxf_wrap(&rect_ent("cut", 10.0, 10.0, 90.0, 90.0));
    let bores = dxf_wrap(&circle_ent("holes", 50.0, 50.0, 10.0));
    let (world, mut h) = world_with(&[("plate", plate), ("bores", bores)]);
    chamfer_tool(&world, &mut h, "CH6");
    let src = SrcRef::Selection(vec![layer_pick("plate", "cut"), layer_pick("bores", "holes")]);

    let path = run_op(&world, &mut h, "CH6", src, chamfer_auto()).expect("generates");
    let (lo, hi) = hole_radii(&path, 50.0, 50.0, 15.0);
    assert!(
        (lo - 9.0).abs() < 0.05 && (hi - 9.0).abs() < 0.05,
        "chamfer hole R10 with 1 mm cone offset must ride INSIDE at R9, got [{lo:.3}, {hi:.3}]"
    );
    let (min_x, max_x) = rect_outer_span(&path, 10.0, 90.0);
    assert!(
        (min_x - 9.0).abs() < 0.05 && (max_x - 91.0).abs() < 0.05,
        "chamfer plate X10..90 with 1 mm cone offset must ride OUTSIDE at [9, 91], got [{min_x:.3}, {max_x:.3}]"
    );
}

#[test]
fn one_drawing_plate_and_hole_contour_auto_matches_before() {
    let one = dxf_wrap(&format!(
        "{}{}",
        rect_ent("cut", 10.0, 10.0, 90.0, 90.0),
        circle_ent("holes", 50.0, 50.0, 10.0),
    ));
    let (world, mut h) = world_with(&[("both", one)]);
    let src = SrcRef::Entity("both".into());
    let path = run_op(&world, &mut h, TOOL, src, contour_auto()).expect("generates");
    let (lo, hi) = hole_radii(&path, 50.0, 50.0, 15.0);
    assert!((lo - 8.0).abs() < 0.05 && (hi - 8.0).abs() < 0.05, "hole inside at R8, got [{lo:.3}, {hi:.3}]");
    let (min_x, max_x) = rect_outer_span(&path, 10.0, 90.0);
    assert!((min_x - 8.0).abs() < 0.05 && (max_x - 92.0).abs() < 0.05, "plate outside at [8, 92], got [{min_x:.3}, {max_x:.3}]");
}

#[test]
fn two_drawings_side_by_side_both_outside_no_question() {
    let left = dxf_wrap(&rect_ent("cut", 10.0, 10.0, 50.0, 50.0));
    let right = dxf_wrap(&circle_ent("cut", 100.0, 30.0, 10.0));
    let (world, mut h) = world_with(&[("left", left), ("right", right)]);
    let src = SrcRef::Selection(vec![layer_pick("left", "cut"), layer_pick("right", "cut")]);

    let infos = operation::sketch_chain_infos(&world, &src);
    assert!(infos.iter().all(|i| i.auto_side == Some(Side::Outside)), "{infos:?}");

    let path = run_op(&world, &mut h, TOOL, src, contour_auto()).expect("generates");
    let (lo, hi) = hole_radii(&path, 100.0, 30.0, 15.0);
    assert!((lo - 12.0).abs() < 0.05 && (hi - 12.0).abs() < 0.05, "separate circle R10 cut outside at R12, got [{lo:.3}, {hi:.3}]");
    let (min_x, max_x) = rect_outer_span(&path, 10.0, 50.0);
    assert!((min_x - 8.0).abs() < 0.05 && (max_x - 52.0).abs() < 0.05, "left plate outside at [8, 52], got [{min_x:.3}, {max_x:.3}]");
}

#[test]
fn two_drawings_moved_into_and_out_of_plate_updates_auto_side() {
    let plate = dxf_wrap(&rect_ent("cut", 10.0, 10.0, 90.0, 90.0));
    let bore = dxf_wrap(&circle_ent("holes", 0.0, 0.0, 10.0));
    let (world, mut h) = world_with(&[("plate", plate), ("bore", bore)]);
    let src = SrcRef::Selection(vec![layer_pick("plate", "cut"), layer_pick("bore", "holes")]);

    // Move bore to (10, 10), crossing plate's corner: ambiguous and must not guess a side.
    run(&world, &mut h, MoveSketch::new(&world, "bore", 10.0, 10.0, 0.0), "move bore crossing");
    let info_cross = operation::sketch_chain_infos(&world, &src);
    let bore_cross = info_cross.iter().find(|i| i.entity == "bore").expect("bore");
    assert_eq!(bore_cross.auto_side, None, "crossing contours must not guess a side");

    // Move bore to (50, 50): inside plate -> Inside.
    run(&world, &mut h, MoveSketch::new(&world, "bore", 50.0, 50.0, 0.0), "move bore in");
    let info_in = operation::sketch_chain_infos(&world, &src);
    assert_eq!(info_in.iter().find(|i| i.entity == "bore").expect("bore").auto_side, Some(Side::Inside));

    // Move bore to (150, 50): outside plate -> Outside.
    run(&world, &mut h, MoveSketch::new(&world, "bore", 150.0, 50.0, 0.0), "move bore out");
    let info_out = operation::sketch_chain_infos(&world, &src);
    assert_eq!(info_out.iter().find(|i| i.entity == "bore").expect("bore").auto_side, Some(Side::Outside));

    // Rotate plate 90 degrees about origin so it covers X-90..-10 Y10..90; move bore into (-50, 50).
    run(&world, &mut h, MoveSketch::new(&world, "plate", 0.0, 0.0, 90.0), "rotate plate");
    run(&world, &mut h, MoveSketch::new(&world, "bore", -50.0, 50.0, 0.0), "move bore into rotated plate");
    let info_rot = operation::sketch_chain_infos(&world, &src);
    assert_eq!(info_rot.iter().find(|i| i.entity == "bore").expect("bore").auto_side, Some(Side::Inside));
}

#[test]
fn two_drawings_unpicked_outer_still_nests_picked_hole() {
    let plate = dxf_wrap(&format!(
        "{}{}",
        rect_ent("cut", 10.0, 10.0, 90.0, 90.0),
        circle_ent("extra", 25.0, 25.0, 4.0),
    ));
    let bores = dxf_wrap(&circle_ent("holes", 50.0, 50.0, 10.0));
    let (world, mut h) = world_with(&[("plate", plate), ("bores", bores)]);
    // Pick plate's "extra" hole and bores's "holes" circle: plate's "cut" outline is unpicked.
    let src = SrcRef::Selection(vec![chain_pick(&world, "plate", "extra"), layer_pick("bores", "holes")]);

    let path = run_op(&world, &mut h, TOOL, src, contour_auto()).expect("generates");
    let (lo, hi) = hole_radii(&path, 50.0, 50.0, 15.0);
    assert!(
        (lo - 8.0).abs() < 0.05 && (hi - 8.0).abs() < 0.05,
        "hole inside unpicked plate outline must still be cut Inside at R8, got [{lo:.3}, {hi:.3}]"
    );
}

#[test]
fn two_drawings_crossing_outlines_are_refused_with_way_out() {
    let plate = dxf_wrap(&rect_ent("cut", 10.0, 10.0, 90.0, 90.0));
    let bores = dxf_wrap(&circle_ent("holes", 90.0, 50.0, 10.0));
    let (world, mut h) = world_with(&[("plate", plate), ("bores", bores)]);
    let src = SrcRef::Selection(vec![layer_pick("plate", "cut"), layer_pick("bores", "holes")]);

    let err = run_op(&world, &mut h, TOOL, src, contour_auto()).expect_err("crossing drawings must refuse");
    assert!(err.contains("cannot determine inside vs outside automatically"), "{err}");
}

#[test]
fn two_drawings_identical_outlines_are_refused_as_ambiguous() {
    let a = dxf_wrap(&rect_ent("cut", 10.0, 10.0, 90.0, 90.0));
    let b = dxf_wrap(&rect_ent("cut", 10.0, 10.0, 90.0, 90.0));
    let (world, mut h) = world_with(&[("a", a), ("b", b)]);
    let src = SrcRef::Selection(vec![layer_pick("a", "cut"), layer_pick("b", "cut")]);

    let err = run_op(&world, &mut h, TOOL, src, contour_auto()).expect_err("identical overlapping drawings must refuse");
    assert!(err.contains("cannot determine inside vs outside automatically"), "{err}");
}

#[test]
fn two_drawings_open_contour_in_one_makes_auto_unsure_for_the_other() {
    let plate = dxf_wrap("0\nLINE\n8\nopen\n10\n10\n20\n10\n11\n90\n21\n10\n0\nLINE\n8\nopen\n10\n90\n20\n10\n11\n90\n21\n90\n0\nLINE\n8\nopen\n10\n90\n20\n90\n11\n10\n21\n90\n0\nLINE\n8\nopen\n10\n10\n20\n90\n11\n10\n21\n15\n");
    let bores = dxf_wrap(&circle_ent("holes", 50.0, 50.0, 10.0));
    let (world, mut h) = world_with(&[("plate", plate), ("bores", bores)]);
    // Open contour picked by itself + closed circle in another drawing.
    let src = SrcRef::Selection(vec![chain_pick(&world, "plate", "open"), layer_pick("bores", "holes")]);

    let err = run_op(&world, &mut h, TOOL, src, contour_auto()).expect_err("open outline in sibling drawing must refuse Auto");
    assert!(err.contains("cannot determine inside vs outside automatically"), "{err}");
}

#[test]
fn two_drawings_plate_and_hole_chamfer_checks_with_note() {
    let plate = dxf_wrap(&rect_ent("cut", 10.0, 10.0, 90.0, 90.0));
    let bores = dxf_wrap(&circle_ent("holes", 50.0, 50.0, 10.0));
    let (world, mut h) = world_with(&[("plate", plate), ("bores", bores)]);
    chamfer_tool(&world, &mut h, "CH6");
    let picks = vec![layer_pick("plate", "cut"), layer_pick("bores", "holes")];
    let params = chamfer_auto();
    let (notes, refusal) = operation::selection_account(&world, None, &picks, &params);
    assert!(refusal.is_none(), "{refusal:?}");
    assert!(notes.iter().any(|n| n.contains("1 outside, 1 inside")), "{notes:?}");
}
