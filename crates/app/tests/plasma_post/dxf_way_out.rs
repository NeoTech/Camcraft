//! #9675: the ways out that the text of a Plasma Profile names, in each drawing of
//! `common/dxf_layouts.rs`, with an engraving line and with closed frames. The pin reads the ways out in
//! the text and follows each one up to the post. The torch keeps clear of the contours that are picked
//! with its own only: beside a window with a gap, which cannot be picked with a side, its lead goes into
//! the window. So a side for each chain is no way out that a text names.
//! Gate map: covers app::operation (dxf_way_out, dxf_outline, contour_sketch_pick, plasma_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::dxf_sketch::layouts::{faults, layouts, Layout, PART};
use super::dxf_sketch::open_contours::{drawing, lines, sides, FRAME};
use super::dxf_sketch::{setup_sketch_plasma_world, stock_plasma_op, TORCH};

use camcraft_app::commands::{CreateOperation, GenerateOperation};
use camcraft_app::model;
use camcraft_app::operation::{self, ChainOverride, ChainSide, FeatureSel, GeoSel, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::sketch;

/// What is wrong with a cut of the closed contours of `l` that `dxf` holds, all picked in one operation:
/// its cuts, its status and its post. `Err` when the operation refuses. The clearance of a contour that
/// is not cut is half of the kerf of 1.5 mm.
fn job(tag: &str, dxf: &str, l: &Layout, each: bool) -> Result<Vec<String>, String> {
    let (dir, world, mut h) = setup_sketch_plasma_world(&format!("9675-way-{tag}"), dxf);
    let _ = std::fs::remove_dir_all(&dir);
    let mut op = stock_plasma_op();
    let (_, sketch) = sketch::find(&world, "plate").expect("plate");
    let part: Vec<_> = sketch.data.chains().closed.iter().filter(|c| PART.contains(&c.layer.as_str())).collect();
    if each {
        let own = |layer: &str| if layer == "holes" { ChainSide::Inside } else { ChainSide::Outside };
        op.chain_overrides =
            part.iter().map(|c| ChainOverride { entity: "plate".into(), chain: c.id, side: Some(own(&c.layer)), reverse: false }).collect();
    }
    let picks = part.iter().map(|c| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(c.id) }).collect();
    h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, SrcRef::Selection(picks), OpParams::PlasmaProfile(op)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Cut").map_err(|e| e.to_string())?);
    let op = model::find_by_name(&world, "Cut").expect("op");
    let mut wrong = faults(&model::toolpath_of(&world, &op).expect("toolpath").path.moves, &l.shapes, &PART, 0.75, 0.75);
    if operation::status_of(&world, &op) != OpStatus::Ok {
        wrong.push("it is not Ok".into());
    }
    wrong.extend(posting::post_setup_unwritten(&world).err().map(|e| format!("it does not post: {e}")));
    Ok(wrong)
}

#[test]
fn each_way_out_of_a_plasma_text_cuts_each_contour_right_and_posts() {
    for l in layouts() {
        for frames in 0..3 {
            let tag = format!("{}-{frames}", l.tag);
            let text = job(&tag, &l.dxf(true, frames), &l, false).expect_err("a line in the drawing");
            let mut ways = vec![("the drawing", job(&tag, &l.dxf(false, 0), &l, false))];
            if text.contains("(per-chain side)") {
                ways.push(("a side on each chain", job(&tag, &l.dxf(true, frames), &l, true)));
            }
            for (way, made) in ways {
                match made {
                    Ok(wrong) => assert!(wrong.is_empty(), "{tag}, {way}: {wrong:?}"),
                    // The torch enters a small hole at its centre, where this island stands: no way out cuts it.
                    Err(e) => assert!(l.tag == "island" && e.contains("is a small hole whose centre stands outside its own cut"), "{tag}, {way}: {e}"),
                }
            }
            for says in ["Close the gap in the drawing. ", "no part of an outline", "each closed contour of the part in one operation", "is no safe way out", FRAME] {
                assert!(text.contains(says), "{tag}: '{says}' is not in: {text}");
            }
            for not in ["per-chain", "two operations", "Inside or Outside"] {
                assert!(!text.contains(not), "{tag}: '{not}' is in: {text}");
            }
        }
    }
}

/// A part 3 mm inside a window that has a gap. The gap is the fault to repair, and the good drawing is cut.
#[test]
fn a_window_with_a_gap_is_told_to_be_closed_and_the_closed_one_is_cut_right() {
    let mut l = layouts().remove(3);
    assert_eq!(l.tag, "nested");
    let (outer, window, part) = ([20.0, 20.0, 180.0, 140.0], [50.0, 40.0, 150.0, 120.0], [53.0, 43.0, 147.0, 117.0]);
    l.shapes[2].form = super::dxf_sketch::layouts::Form::Rect(part);
    l.shapes.truncate(3);
    let open = lines("holes", &[[50.0, 40.0, 150.0, 40.0], [150.0, 40.0, 150.0, 120.0], [150.0, 120.0, 50.0, 120.0], [50.0, 120.0, 50.0, 40.05]]);
    let rest = sides("cut", outer, 0.0) + &sides("stays", part, 0.0);
    let text = job("gap", &drawing(&(rest.clone() + &open)), &l, false).expect_err("a window with a gap");
    assert!(text.contains("a gap of 0.050 mm") && text.contains("Close the gap in the drawing. ") && !text.contains("per-chain"), "{text}");
    assert_eq!(job("closed", &drawing(&(rest + &sides("holes", window, 0.0))), &l, false), Ok(Vec::new()));
}

/// #10294: picking a small hole (r=14) without picking the island inside it
/// (r=5 or r=3) must refuse naming the unpicked island; without an island it
/// produces identical moves; adding an island afterward marks the saved path
/// `Stale` and blocks posting.
#[test]
fn small_hole_refuses_unpicked_island_and_keeps_alone_hole_identical() {
    let circle = |layer: &str, r: f64| {
        format!("0\nCIRCLE\n8\n{layer}\n10\n80\n20\n60\n40\n{r}\n")
    };
    let plate = sides("cut", [20.0, 20.0, 140.0, 100.0], 0.0);
    for r in [5.0, 3.0] {
        let dxf = drawing(&(plate.clone() + &circle("holes", 14.0) + &circle("stays", r)));
        let (dir, world, mut h) = setup_sketch_plasma_world(&format!("10294-r{r}"), &dxf);
        let _ = std::fs::remove_dir_all(&dir);
        let (_, sk) = sketch::find(&world, "plate").expect("plate");
        let hole = sk.data.chains().closed.iter().find(|c| c.layer == "holes").expect("hole");
        let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(hole.id) }];
        h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, SrcRef::Selection(picks), OpParams::PlasmaProfile(stock_plasma_op())).expect("op"));
        let err = match GenerateOperation::new(&world, "Cut") {
            Err(e) => e.to_string(),
            Ok(_) => panic!("island r={r} inside small hole must refuse"),
        };
        assert!(err.contains("unpicked contour") && err.contains("small hole"), "r={r}: {err}");
    }

    // Hole with no island inside generates, posts, and matches the same moves.
    let no_island = drawing(&(plate.clone() + &circle("holes", 14.0)));
    let (dir, world, mut h) = setup_sketch_plasma_world("10294-clear", &no_island);
    let _ = std::fs::remove_dir_all(&dir);
    let (_, sk) = sketch::find(&world, "plate").expect("plate");
    let hole = sk.data.chains().closed.iter().find(|c| c.layer == "holes").expect("hole");
    let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(hole.id) }];
    h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, SrcRef::Selection(picks), OpParams::PlasmaProfile(stock_plasma_op())).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Cut").expect("clear small hole generates"));
    let op_e = model::find_by_name(&world, "Cut").expect("op");
    assert_eq!(operation::status_of(&world, &op_e), OpStatus::Ok);
    let _ = posting::post_setup_unwritten(&world).expect("clear small hole posts");

    // Replacing the drawing with an island inside the hole marks the saved path Stale and blocks posting.
    h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, "plate").expect("delete"));
    let with_island = drawing(&(plate + &circle("holes", 14.0) + &circle("stays", 5.0)));
    h.execute(
        &world,
        camcraft_app::commands::ImportDxf::from_bytes(&world, None, "plate.dxf", with_island.as_bytes(), &camcraft_app::commands::DxfOptions::default())
            .expect("reimport"),
    );
    assert_eq!(operation::status_of(&world, &op_e), OpStatus::Stale);
    let why = posting::post_setup_unwritten(&world).expect_err("stale path through island must not post");
    assert!(why.contains("regenerate before posting") || why.contains("Cut"), "{why}");
}
