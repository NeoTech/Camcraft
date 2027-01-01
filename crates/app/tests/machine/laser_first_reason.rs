//! #10159: two holes of one Laser Profile for which the drawing gives no side for two different reasons
//! (`common/dxf_reasons.rs`), up to the post. A laser has no side to state, so no answer hides the other
//! reason. The order of the texts is the same as in the three other operations.
//! Gate map: covers app::operation (dxf_sides, dxf_way_out, laser_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::laser_open_contours::layouts::{faults, posted_faults, HOLES_OR_PARTS};
use super::laser_open_contours::reasons::{drawings, pairs, picks, shapes, tells_the_first, Reason};
use super::*;

/// What is wrong with a cut of the two holes, with their plates when `plates` is set, in its moves and in
/// its post; `Err` when it asks.
fn made(pair: [Reason; 2], one: bool, plates: bool) -> Result<Vec<String>, String> {
    let drawn = drawings(pair, one);
    let (world, mut h) = doc_of(&drawn[0].1);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 260.0, dy: 200.0, dz: 3.0 }, Location::default()).expect("stock"));
    for (name, dxf) in &drawn[1..] {
        let file = format!("{name}.dxf");
        h.execute(&world, ImportDxf::from_bytes(&world, None, &file, dxf.as_bytes(), &DxfOptions::default()).expect("the second drawing"));
        h.execute(&world, MoveSketch::new(&world, name, AT.0, AT.1, 0.0).expect("place the sketch"));
    }
    h.execute(&world, SelectPost::new(&world, PostRef::Named(POST.into())).expect("select the laser post"));
    let path = match cut_picks(&world, &mut h, picks(&world, one, plates)) {
        Ok(path) => path,
        Err(e) => {
            assert!(posting::post_setup_unwritten(&world).is_err(), "an operation that asks does not post");
            return Err(e);
        }
    };
    let back = |mut m: camcraft_app::cl::Move| {
        for q in [&mut m.from, &mut m.to] {
            (q.x, q.y) = (q.x - AT.0, q.y - AT.1);
        }
        if let Some(arc) = &mut m.arc {
            (arc.center.x, arc.center.y) = (arc.center.x - AT.0, arc.center.y - AT.1);
        }
        m
    };
    let moves: Vec<_> = path.moves.iter().copied().map(back).collect();
    let of: &[&str] = if plates { &["cut", "holes"] } else { &["holes"] };
    let mut wrong = faults(&moves, &shapes(), of, 0.1, 0.1);
    let posted = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{pair:?}: it does not post: {e}"));
    wrong.extend(posted_faults(&posted, &shapes(), of, 0.1, [AT.0, AT.1]));
    Ok(wrong)
}

#[test]
fn the_reason_that_the_picks_do_not_repair_is_told_first_for_each_pair() {
    let mut wrong = Vec::new();
    for (pair, one) in pairs() {
        let tag = format!("{pair:?}, one drawing {one}");
        let text = made(pair, one, false).expect_err(&tag);
        if text.contains(HOLES_OR_PARTS) {
            wrong.push(tag);
            continue;
        }
        tells_the_first(&tag, &text, pair);
    }
    assert!(wrong.is_empty(), "the question for the picks comes before a fault of the drawing:\n{}", wrong.join("\n"));
}

/// The way out for holes: each contour of the part round them is picked too. Each plate must be good.
#[test]
fn with_no_fault_in_the_drawings_the_picks_that_the_text_names_are_right_up_to_the_post() {
    for one in [true, false] {
        let text = made([Reason::NotCut; 2], one, false).expect_err("no outline is cut");
        assert!(text.contains(HOLES_OR_PARTS) && text.contains("If they are holes, pick each contour of the part round them too"), "{text}");
        assert_eq!(made([Reason::NotCut; 2], one, true), Ok(Vec::new()), "one drawing {one}");
    }
}
