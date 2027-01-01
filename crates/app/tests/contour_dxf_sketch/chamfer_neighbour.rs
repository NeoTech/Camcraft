//! #10357: a 2D Chamfer on a DXF drawing must not cut over an unpicked
//! neighbour contour (closed or open with a gap), keeps identical moves when
//! clear, and marks a pre-fix saved path `Stale` so it cannot post.
//! Gate map: covers app::operation (chamfer_sketch, chamfer_sketch_clear, stamp)
//! and app::posting. Provenance: synthetic DXF fixture matching #10357.

use super::*;
use camcraft_app::posting;

const CHAMFER_TOOL: &str = "CM-0600-90";

fn rect(layer: &str, half: f64) -> String {
    format!(
        "0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n\
         10\n-{half}\n20\n-{half}\n\
         10\n{half}\n20\n-{half}\n\
         10\n{half}\n20\n{half}\n\
         10\n-{half}\n20\n{half}\n"
    )
}

fn open_rect(layer: &str, half: f64) -> String {
    // Same square window with a 2 mm gap in its bottom side.
    format!(
        "0\nLWPOLYLINE\n8\n{layer}\n90\n5\n70\n0\n\
         10\n-1\n20\n-{half}\n\
         10\n-{half}\n20\n-{half}\n\
         10\n-{half}\n20\n{half}\n\
         10\n{half}\n20\n{half}\n\
         10\n{half}\n20\n-{half}\n\
         10\n1\n20\n-{half}\n"
    )
    .replace("90\n5", "90\n6")
}

/// 100 mm square plate, square window at gap `space` from the 40 mm part.
fn drawing(space: f64, gap_in_window: bool) -> String {
    let win_half = 20.0 + space;
    let window = if gap_in_window {
        open_rect("window", win_half)
    } else {
        rect("window", win_half)
    };
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}{}0\nENDSEC\n0\nEOF\n",
        rect("plate", 50.0),
        window,
        rect("part", 20.0),
    )
}

fn chamfer_params() -> OpParams {
    let mut params = operation::seed_params(OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D {
        width,
        angle_deg,
        minimum_cone_radius,
        side,
        clearance_z,
        top_z,
        tolerance,
        ..
    } = &mut params
    {
        *width = 0.5;
        *angle_deg = 45.0;
        *minimum_cone_radius = 0.75;
        *side = Side::Outside;
        *clearance_z = Height::fixed(20.0);
        *top_z = Height::fixed(10.0);
        *tolerance = 0.01;
    }
    params
}

fn fixture(tag: &str, space: f64, gap_in_window: bool) -> (World, History, SrcRef) {
    let world = new_world();
    let mut history = History::default();
    run(
        &world,
        &mut history,
        SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 120.0, dz: 10.0 }, Location::default()),
        "stock",
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == CHAMFER_TOOL).expect("tool").1;
    run(&world, &mut history, AddTool::new(&world, CHAMFER_TOOL, tool), "tool");
    let text = drawing(space, gap_in_window);
    run(
        &world,
        &mut history,
        ImportDxf::from_bytes(&world, None, &format!("{tag}.dxf"), text.as_bytes(), &DxfOptions::default()),
        "import dxf",
    );
    let src = SrcRef::Selection(vec![GeoSel {
        entity: tag.to_owned(),
        feature: FeatureSel::SketchLayer("part".into()),
    }]);
    (world, history, src)
}

#[test]
fn chamfer_refuses_close_unpicked_window_closed_and_open() {
    for gap in [false, true] {
        for space in [1.0, 1.8] {
            let tag = format!("ch10357-{}-{space}", if gap { "open" } else { "closed" });
            let (world, mut history, src) = fixture(&tag, space, gap);
            run(
                &world,
                &mut history,
                CreateOperation::new(&world, "Break", CHAMFER_TOOL, src, chamfer_params()),
                "create chamfer",
            );
            let err = match GenerateOperation::new(&world, "Break") {
                Err(e) => e.to_string(),
                Ok(_) => panic!("space {space} gap={gap} must refuse"),
            };
            assert!(err.contains("window") || err.contains("chain"), "missing contour name: {err}");
            assert!(err.contains("2.000"), "missing required clearance 2.000 mm: {err}");
        }
    }
}

#[test]
fn chamfer_with_sufficient_clearance_keeps_same_moves() {
    let (w_win, mut h_win, src_win) = fixture("ch10357-clear-win", 2.5, false);
    run(&w_win, &mut h_win, CreateOperation::new(&w_win, "Break", CHAMFER_TOOL, src_win, chamfer_params()), "create");
    run(&w_win, &mut h_win, GenerateOperation::new(&w_win, "Break"), "generate clear window");
    let with_win = model::toolpath_of(&w_win, &model::find_by_name(&w_win, "Break").unwrap()).unwrap().path;

    // Compare against the same 40 mm square part alone (no window).
    let w_alone = new_world();
    let mut h_alone = History::default();
    run(
        &w_alone,
        &mut h_alone,
        SetStock::new(&w_alone, StockShape::Box { dx: 120.0, dy: 120.0, dz: 10.0 }, Location::default()),
        "stock",
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == CHAMFER_TOOL).expect("tool").1;
    run(&w_alone, &mut h_alone, AddTool::new(&w_alone, CHAMFER_TOOL, tool), "tool");
    let solo = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n",
        rect("part", 20.0),
    );
    run(
        &w_alone,
        &mut h_alone,
        ImportDxf::from_bytes(&w_alone, None, "solo.dxf", solo.as_bytes(), &DxfOptions::default()),
        "solo dxf",
    );
    let src_alone = SrcRef::Selection(vec![GeoSel {
        entity: "solo".into(),
        feature: FeatureSel::SketchLayer("part".into()),
    }]);
    run(&w_alone, &mut h_alone, CreateOperation::new(&w_alone, "Break", CHAMFER_TOOL, src_alone, chamfer_params()), "create");
    run(&w_alone, &mut h_alone, GenerateOperation::new(&w_alone, "Break"), "generate solo");
    let alone = model::toolpath_of(&w_alone, &model::find_by_name(&w_alone, "Break").unwrap()).unwrap().path;

    assert_eq!(with_win.moves, alone.moves, "clear 2.5 mm window must produce identical moves");
}

#[test]
fn saved_overlapping_chamfer_reads_stale_and_does_not_post() {
    let (world, mut history, src) = fixture("ch10357-stale", 2.5, false);
    run(&world, &mut history, CreateOperation::new(&world, "Break", CHAMFER_TOOL, src, chamfer_params()), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Break"), "generate clear");
    let op_e = model::find_by_name(&world, "Break").expect("op");
    assert_eq!(operation::status_of(&world, &op_e), OpStatus::Ok);

    // Move the unpicked window inward to 1.0 mm: the saved path now cuts over it,
    // must read Stale, and must not post.
    run(&world, &mut history, camcraft_app::commands::DeleteEntity::new(&world, "ch10357-stale"), "delete old");
    let close = drawing(1.0, false);
    run(
        &world,
        &mut history,
        ImportDxf::from_bytes(&world, None, "ch10357-stale.dxf", close.as_bytes(), &DxfOptions::default()),
        "import close",
    );
    assert_eq!(operation::status_of(&world, &op_e), OpStatus::Stale);
    let why = posting::post_setup_unwritten(&world).expect_err("stale overlapping chamfer must not post");
    assert!(why.contains("regenerate before posting") || why.contains("Break"), "{why}");
}
