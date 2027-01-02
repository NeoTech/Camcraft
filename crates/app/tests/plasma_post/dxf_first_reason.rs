//! #10159: two holes of one Plasma Profile for which Auto asks for two different reasons
//! (`common/dxf_reasons.rs`), up to the post. The text of the hole in a good plate says to set its
//! side to Inside, and with those sides nothing asks for the other hole. So the fault of the drawing is told first.
//! Gate map: covers app::operation (dxf_sides, dxf_way_out, contour_sketch_pick, plasma_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::dxf_sketch::layouts::{faults, posted_faults, HOLES_OR_PARTS};
use super::dxf_sketch::reasons::{drawings, pairs, picks, shapes, tells_the_first, Reason};
use super::dxf_sketch::{setup_sketch_plasma_world, stock_plasma_op, TORCH};

use camcraft_app::commands::{CreateOperation, DxfOptions, GenerateOperation, ImportDxf};
use camcraft_app::model;
use camcraft_app::operation::{ChainOverride, ChainSide, FeatureSel, OpParams, SrcRef};
use camcraft_app::posting;

/// What is wrong with a cut of the two holes, in its moves and in its post; `Err` when it asks. `inside`
/// has the side Inside for the first holes, as many as it says.
fn made(pair: [Reason; 2], one: bool, inside: usize) -> Result<Vec<String>, String> {
    let drawn = drawings(pair, one);
    let (dir, world, mut h) = setup_sketch_plasma_world(&format!("10159-first-{one}-{pair:?}-{inside}"), &drawn[0].1);
    let _ = std::fs::remove_dir_all(&dir);
    for (name, dxf) in &drawn[1..] {
        let file = format!("{name}.dxf");
        h.execute(&world, ImportDxf::from_bytes(&world, None, &file, dxf.as_bytes(), &DxfOptions::default()).expect("the second drawing"));
    }
    let picks = picks(&world, one, false);
    let mut op = stock_plasma_op();
    for pick in &picks[..inside] {
        let FeatureSel::SketchChain(chain) = pick.feature else { panic!("a chain") };
        op.chain_overrides.push(ChainOverride { entity: pick.entity.clone(), chain, side: Some(ChainSide::Inside), reverse: false });
    }
    h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, SrcRef::Selection(picks), OpParams::PlasmaProfile(op)).expect("op"));
    let cut = match GenerateOperation::new(&world, "Cut") {
        Ok(cut) => cut,
        Err(e) => {
            assert!(posting::post_setup_unwritten(&world).is_err(), "an operation that asks does not post");
            return Err(e.to_string());
        }
    };
    h.execute(&world, cut);
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "Cut").expect("op")).expect("toolpath").path;
    let mut wrong = faults(&path.moves, &shapes(), &["holes"], 0.75, 0.75);
    let posted = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{pair:?}: it does not post: {e}"));
    wrong.extend(posted_faults(&posted, &shapes(), &["holes"], 0.75, [0.0; 2]));
    Ok(wrong)
}

#[test]
fn the_reason_that_a_side_does_not_repair_is_told_first_for_each_pair() {
    let mut wrong = Vec::new();
    for (pair, one) in pairs() {
        let tag = format!("{pair:?}, one drawing {one}");
        let text = made(pair, one, 0).expect_err(&tag);
        if text.contains(HOLES_OR_PARTS) {
            wrong.push(format!("{tag}: it says to set a side, and with Inside: {:?}", made(pair, one, 2)));
            continue;
        }
        tells_the_first(&tag, &text, pair);
    }
    assert!(wrong.is_empty(), "a text leads past a fault of the drawing:\n{}", wrong.join("\n"));
}

/// A side for the first hole only. The fault at a hole that has its side is told before the question for
/// the other one, because a side is no repair of it. A double line at a hole with a side is not told: the
/// text then speaks of the hole that has no side.
#[test]
fn a_fault_at_a_hole_with_a_stated_side_is_told_while_the_other_one_asks() {
    for one in [true, false] {
        for fault in [Reason::Crossing, Reason::Gap, Reason::Hatch] {
            let pair = [fault, Reason::NotCut];
            tells_the_first(&format!("{fault:?}, one drawing {one}"), &made(pair, one, 1).expect_err("the second hole asks"), pair);
        }
        for first in [Reason::Twice, Reason::NotCut] {
            let text = made([first, Reason::NotCut], one, 1).expect_err("the second hole asks");
            assert!(text.contains(HOLES_OR_PARTS) && !text.contains(Reason::Twice.says()), "{first:?}, one drawing {one}: {text}");
        }
    }
}

#[test]
fn with_no_fault_in_the_drawings_the_side_that_the_text_names_is_right_up_to_the_post() {
    for one in [true, false] {
        let text = made([Reason::NotCut; 2], one, 0).expect_err("no outline is cut");
        assert!(text.contains(HOLES_OR_PARTS) && text.contains("Inside for each one that is a hole, and Outside for each one that is a part or an island."), "{text}");
        assert_eq!(made([Reason::NotCut; 2], one, 2), Ok(Vec::new()), "one drawing {one}");
    }
}
