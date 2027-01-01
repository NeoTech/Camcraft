//! #10159: two holes of one 2D Contour or 2D Chamfer, for which Auto asks for two different reasons
//! (`common/dxf_reasons.rs`). The text of the hole in a good plate says "set Side to Inside", and with that
//! side nothing asks for the other hole. So the fault of the drawing is told first. Each test goes up to
//! the post: with Auto, and with the side that a text names.
//! Gate map: covers app::operation (dxf_sides, dxf_way_out, contour_sketch_pick, chamfer_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::broken_outline::{sheet, CONE};
use super::layouts::{faults, posted_faults, HOLES_OR_PARTS};
use super::reasons::{drawings, pairs, picks, shapes, tells_the_first, Reason};
use super::way_out::with_side;
use super::*;

/// What is wrong with a cut of the two holes, in its moves and in its post; `Err` when it asks.
fn made(pair: [Reason; 2], one: bool, contour: bool, side: Side) -> Result<Vec<String>, String> {
    let drawn = drawings(pair, one);
    let (dir, world, mut h) = sheet(&format!("first-{contour}-{one}-{pair:?}-{side:?}"), &drawn[0].1);
    let _ = std::fs::remove_dir_all(&dir);
    for (name, dxf) in &drawn[1..] {
        let file = format!("{name}.dxf");
        run(&world, &mut h, ImportDxf::from_bytes(&world, None, &file, dxf.as_bytes(), &DxfOptions::default()), "the second drawing");
    }
    let src = SrcRef::Selection(picks(&world, one, false));
    run(&world, &mut h, CreateOperation::new(&world, "Cut", if contour { TOOL } else { CONE }, src, with_side(contour, side)), "operation");
    posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    let cut = match GenerateOperation::new(&world, "Cut") {
        Ok(cut) => cut,
        Err(e) => {
            assert!(posting::post_setup_unwritten(&world).is_err(), "an operation that asks does not post");
            return Err(e.to_string());
        }
    };
    h.execute(&world, cut);
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "Cut").expect("op")).expect("toolpath").path;
    let (r, clear) = if contour { (2.0, 2.0) } else { (0.6, 1.1) };
    let mut wrong = faults(&path.moves, &shapes(), &["holes"], r, clear);
    let posted = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{pair:?}: it does not post: {e}"));
    wrong.extend(posted_faults(&posted, &shapes(), &["holes"], r, [0.0; 2]));
    Ok(wrong)
}

/// The text of the two holes on Auto.
fn asks(pair: [Reason; 2], one: bool, contour: bool) -> String {
    made(pair, one, contour, Side::Auto).err().unwrap_or_else(|| panic!("contour {contour}, {pair:?}, one drawing {one}: it is cut"))
}

#[test]
fn the_reason_that_a_side_does_not_repair_is_told_first_for_each_pair() {
    let mut wrong = Vec::new();
    for contour in [true, false] {
        for (pair, one) in pairs() {
            let tag = format!("contour {contour}, {pair:?}, one drawing {one}");
            let text = asks(pair, one, contour);
            if text.contains(HOLES_OR_PARTS) {
                let then = made(pair, one, contour, Side::Inside);
                wrong.push(format!("{tag}: it says to set a side, and with Inside: {then:?}"));
                continue;
            }
            tells_the_first(&tag, &text, pair);
            // A 2D Chamfer has no lead, so its texts for a gap, a HATCH and a double line can name Inside for holes.
            let names_inside = text.contains("Inside for the holes");
            assert_eq!(names_inside, !contour && !pair.contains(&Reason::Crossing), "{tag}: {text}");
            if names_inside {
                assert_eq!(made(pair, one, contour, Side::Inside), Ok(Vec::new()), "{tag}: the side that the text names");
            }
        }
    }
    assert!(wrong.is_empty(), "a text leads past a fault of the drawing:\n{}", wrong.join("\n"));
}

#[test]
fn with_no_fault_in_the_drawings_the_side_that_the_text_names_is_right_up_to_the_post() {
    for contour in [true, false] {
        for one in [true, false] {
            let text = asks([Reason::NotCut; 2], one, contour);
            assert!(text.contains(HOLES_OR_PARTS) && text.contains("If they are holes, set Side to Inside."), "{text}");
            assert_eq!(made([Reason::NotCut; 2], one, contour, Side::Inside), Ok(Vec::new()), "contour {contour}, one drawing {one}");
        }
    }
}
