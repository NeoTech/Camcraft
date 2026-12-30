//! #9675: the ways out that a refused Auto side names, in a job that needs both sides: a plate with
//! holes and an island, with an engraving line, and with a closed frame round it. Each way out of
//! the text cuts each contour on its right side. No text offers one Side of the operation for
//! contours that need two: that Side goes to each chain (pre-read 8222097677 of #9707, finding 1).
//! Gate map: covers app::operation (dxf_way_out, dxf_outline, contour_sketch_pick, chamfer_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::broken_outline::{chamfer, cut};
use super::open_contours::{drawing, lines, mixed, sides, stands, FRAME, RINGS};
use super::*;
use camcraft_app::cl::Toolpath;

pub(super) fn layers(names: &[&str]) -> SrcRef {
    SrcRef::Selection(names.iter().map(|n| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer((*n).into()) }).collect())
}

pub(super) fn with_side(contour: bool, to: Side) -> OpParams {
    let mut params = if contour { stock_contour_params() } else { chamfer() };
    if let OpParams::Contour { side, .. } | OpParams::Chamfer2D { side, .. } = &mut params {
        *side = to;
    }
    params
}

/// Where the feeds stand beside each contour. The contour tool stands 2 mm off its line, and the
/// centre of the cone less.
pub(super) fn off(path: &Toolpath) -> [Option<f64>; 5] {
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| [m.to.x, m.to.y]).collect();
    stands(&feeds, 2.5)
}

pub(super) fn why(made: Result<Toolpath, String>, tag: &str) -> String {
    made.err().unwrap_or_else(|| panic!("{tag}: it is cut"))
}

/// The side of ring `i`, or of the plate (4), as a person states it from the text.
fn right_side(i: usize) -> Side {
    if RINGS.get(i).is_some_and(|r| r.2) { Side::Inside } else { Side::Outside }
}

pub(super) fn all_right(tag: &str, off: [Option<f64>; 5], cut: &[usize]) {
    for i in 0..5 {
        match off[i] {
            Some(d) if cut.contains(&i) => assert_eq!(d > 0.0, right_side(i) == Side::Outside, "{tag}: contour {i} stands {d}: {off:?}"),
            None if !cut.contains(&i) => {}
            other => panic!("{tag}: contour {i} is at {other:?}, cut are {cut:?}: {off:?}"),
        }
    }
}

#[test]
fn a_job_with_both_sides_is_told_ways_out_that_cut_each_contour_right() {
    for (contour, frame) in [(true, false), (true, true), (false, false), (false, true)] {
        let tag = format!("mixed-{contour}-{frame}");
        let auto = |mark, frame| cut(&tag, &mixed(mark, frame), |_| (layers(&["cut", "holes", "stays"]), with_side(contour, Side::Auto)));
        let text = why(auto(true, frame), &tag);
        for says in ["Close the gap in the drawing, or", "in two operations", "Outside", "the outlines and the islands that stay", "Inside", "the holes", "no part of an outline", FRAME] {
            assert!(text.contains(says), "{tag}: '{says}' is not in: {text}");
        }
        // One Side for this chain and for each other one is what the text must not offer.
        assert!(!text.contains("set the Side of the operation"), "{tag}: {text}");
        assert_eq!(text.contains("per-chain side"), contour, "{tag}: a 2D Chamfer has no side for a chain: {text}");
        assert_eq!(text.matches("Closed loop").count(), 1, "{tag}: the chain is named one time: {text}");
        // Way out 1: two operations, each with its Side. The frame may stay.
        let outside = cut(&tag, &mixed(true, frame), |_| (layers(&["cut", "stays"]), with_side(contour, Side::Outside))).expect("the outlines");
        all_right(&tag, off(&outside), &[3, 4]);
        let inside = cut(&tag, &mixed(true, frame), |_| (layers(&["holes"]), with_side(contour, Side::Inside))).expect("the holes");
        all_right(&tag, off(&inside), &[0, 1, 2]);
        // Way out 2: a drawing without the line, and without the frame as the text says.
        all_right(&tag, off(&auto(false, false).expect("the good drawing")), &[0, 1, 2, 3, 4]);
    }
}

/// What the text of a 2D Chamfer said before: one Side for the whole job is wrong for a part of it.
#[test]
fn one_side_for_a_job_that_needs_two_is_wrong_for_a_part_of_it() {
    for contour in [true, false] {
        for side in [Side::Outside, Side::Inside] {
            let made = cut("one-side", &mixed(true, false), |_| (layers(&["cut", "holes"]), with_side(contour, side))).expect("a stated side");
            let off = off(&made);
            let wrong = [0, 1, 2, 4].into_iter().filter(|&i| off[i].is_some_and(|d| (d > 0.0) != (right_side(i) == Side::Outside))).count();
            assert_eq!(wrong, if side == Side::Outside { 3 } else { 1 }, "{contour} {side:?}: {off:?}");
        }
    }
}

/// The side of each chain, as the text of a 2D Contour offers it, with the frame in the drawing.
#[test]
fn a_side_on_each_chain_cuts_the_job_right_in_a_frame() {
    let made = cut("each-chain", &mixed(true, true), |world| {
        let (_, sketch) = sketch::find(world, "plate").expect("plate");
        let mut params = with_side(true, Side::Auto);
        if let OpParams::Contour { chain_overrides, .. } = &mut params {
            let row = |layer: &str, side| {
                let of = |c: &camcraft_app::geometry::sketch_chains::ClosedChain| ChainOverride { entity: "plate".into(), chain: c.id, side: Some(side), reverse: false };
                sketch.data.chains().closed.iter().filter(|c| c.layer == layer).map(of).collect::<Vec<_>>()
            };
            *chain_overrides = [row("cut", ChainSide::Outside), row("holes", ChainSide::Inside), row("stays", ChainSide::Outside)].concat();
        }
        (layers(&["cut", "holes", "stays"]), params)
    });
    all_right("each-chain", off(&made.expect("each side is stated")), &[0, 1, 2, 3, 4]);
}

/// A drawing or a layer with a gap says it too: with the gap closed, a frame turns the sides round.
#[test]
fn a_broken_outline_and_an_open_chamfer_chain_name_the_frame() {
    let open = drawing(&lines("cut", &[[0.0, 0.0, 100.0, 0.0], [100.0, 0.0, 100.0, 60.0], [100.0, 60.0, 0.0, 0.05]]));
    for contour in [true, false] {
        let text = why(cut("frame-gap", &open, |_| (layers(&["cut"]), with_side(contour, Side::Auto))), "frame-gap");
        assert!(text.contains("0.050 mm") && text.contains(FRAME), "{contour}: {text}");
    }
}

/// Review 6560590978: a centre mark has its ends nearer to each other than the two halves of the
/// outline have theirs. The gap that the person must close is the one between the halves.
#[test]
fn the_smallest_gap_is_named_and_not_the_shortest_contour() {
    let halves = lines("cut", &[[0.0, 0.05, 0.0, 60.0], [0.0, 60.0, 100.0, 60.0], [100.0, 60.0, 100.0, 0.05], [100.0, 0.0, 0.0, 0.0]]);
    let mark = lines("marks", &[[48.5, 30.0, 51.5, 30.0], [50.0, 28.5, 50.0, 31.5]]);
    let dxf = drawing(&(mark + &halves + &sides("ring", [30.0, 20.0, 70.0, 40.0], 0.0)));
    let text = why(cut("smallest", &dxf, |_| (layers(&["ring"]), with_side(true, Side::Auto))), "smallest");
    assert!(text.contains("on layer 'cut'") && text.contains("a gap of 0.050 mm") && text.contains("3 more contours"), "{text}");
}
