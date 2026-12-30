//! #9675, #9642: a Laser Profile reads the side of a picked ring from the drawing, so it asks while
//! a contour of the drawing is open. It has no side for one ring: the way out is the drawing. An
//! open contour that is picked by itself and that the ring holds is stated, and that ring is cut.
//! Gate map: covers app::operation (dxf_outline, laser_sketch).
//! Provenance: our own tests over our own made-up drawings.

#[path = "../common/open_contours.rs"]
mod open_contours;

use super::*;
use open_contours::{beside_a_large_sheet, broken, good_with_lines, met_corners, mixed, stands, FRAME};

const ASKS: [&str; 5] = [
    "cannot determine inside vs outside automatically", "a contour that is not closed", "Close the gap in the drawing",
    "A laser profile has no side for one chain", FRAME,
];

fn refuses(tag: &str, made: Result<camcraft_app::cl::Toolpath, String>) {
    let why = made.err().unwrap_or_else(|| panic!("{tag}: the ring is cut"));
    for text in ASKS {
        assert!(why.contains(text), "{tag}: '{text}' is not in: {why}");
    }
}

#[test]
fn a_picked_ring_beside_an_open_contour_asks_and_the_closed_drawing_is_cut() {
    let jobs = broken().into_iter().chain(met_corners()).chain(good_with_lines()).chain([beside_a_large_sheet("sheet-900", 4.0, 30, 1000)]);
    for job in jobs {
        let (world, mut h) = doc_of(&job.open);
        refuses(job.tag, cut_picks(&world, &mut h, vec![layer("ring")]));
        let (world, mut h) = doc_of(&job.closed);
        // Each contour round the ring is cut too: the side of the ring is read from them (#10159).
        let picks = if job.hole { vec![layer("ring"), layer("window")] } else { vec![layer("ring"), layer("window"), layer("outer")] };
        let p = cut_picks(&world, &mut h, picks).unwrap_or_else(|e| panic!("{}: {e}", job.tag));
        let [x, y, r] = job.ring;
        let (cx, cy) = (x + AT.0, y + AT.1);
        // The run that goes round the ring, with its leads. Half of the kerf of 0.2 mm stands on the waste side.
        let reach = |run: &Vec<(f64, f64)>| run.iter().map(|q| (q.0 - cx).hypot(q.1 - cy)).fold((f64::INFINITY, 0.0_f64), |(lo, hi), d| (lo.min(d), hi.max(d)));
        let round: Vec<_> = cuts(&p).iter().map(reach).filter(|(near, far)| *near > r - 3.0 && *far < r + 3.0).collect();
        assert_eq!(round.len(), 1, "{}: one cut round the ring", job.tag);
        let (near, far) = round[0];
        let right = if job.hole { (far - r + 0.1).abs() < 0.01 } else { (near - r - 0.1).abs() < 0.01 };
        assert!(right, "{}: a ring of radius {r} is cut from {near} to {far}", job.tag);
    }
}

/// The steps of a person who follows the texts, in a plate with holes and an island, with a line and
/// a closed frame (pre-read 8222097677 of #9707, finding 3). No step says to take the whole profile
/// or to pick the frame, which would cut each side wrong. The last step is the right cut.
#[test]
fn the_texts_lead_to_a_drawing_without_the_lines_and_without_the_frame() {
    let picks = || vec![layer("cut"), layer("holes"), layer("stays")];
    let made = |mark, frame| {
        let (world, mut h) = doc_of(&mixed(mark, frame));
        cut_picks(&world, &mut h, picks())
    };
    let of = |why: &str| {
        for text in ["take the whole profile", "Pick also each closed outline that", "per-chain", "Inside or Outside"] {
            assert!(!why.contains(text), "'{text}' is in: {why}");
        }
        assert!(why.contains(FRAME) || why.contains("If that contour is a frame, take it out of the drawing"), "{why}");
    };
    // The whole drawing with the line, then the picks, then the drawing without the line.
    let (world, _) = doc_of(&mixed(true, true));
    let whole = GenerateOperation::new(&world, "Laser1").err().expect("a line in the drawing").to_string();
    of(&whole);
    assert!(whole.contains("in a part without holes") && whole.contains("needs a drawing without the lines"), "{whole}");
    of(&made(true, true).expect_err("a line beside the holes"));
    let turned = made(false, true).expect_err("the frame turns the sides round");
    of(&turned);
    assert!(turned.contains("a contour that this operation does not cut stands round it"), "{turned}");
    let p = made(false, false).expect("the drawing without the line and the frame");
    let at: Vec<_> = cuts(&p).concat().iter().map(|q| [q.0 - AT.0, q.1 - AT.1]).collect();
    let off = stands(&at, 0.15).map(|d| d.map(|d| (d * 10.0).round() / 10.0));
    assert_eq!(off, [Some(-0.1), Some(-0.1), Some(-0.1), Some(0.1), Some(0.1)]);
}

/// #10159: a laser has no side for a ring, so a frame that is not cut refuses each pick in it, and
/// the whole drawing, which `same_sides` did not read. The way out is the drawing without the frame.
#[test]
fn a_frame_refuses_each_pick_in_it_and_the_whole_drawing() {
    let whole = |dxf: &str| {
        let (world, _) = doc_of(dxf);
        GenerateOperation::new(&world, "Laser1").map(|_| ()).map_err(|e| e.to_string())
    };
    let framed = mixed(false, true);
    for picks in [&["cut"][..], &["holes"], &["holes", "stays"], &["cut", "holes", "stays"]] {
        let (world, mut h) = doc_of(&framed);
        let why = cut_picks(&world, &mut h, picks.iter().map(|l| layer(l)).collect()).expect_err("a frame that is not cut");
        assert!(why.contains("on layer 'frame'") && why.contains("take it out of the drawing"), "{picks:?}: {why}");
        assert!(!why.contains("Inside or Outside") && !why.contains("two operations"), "a laser has no side: {why}");
    }
    let why = whole(&framed).expect_err("the whole drawing with the frame");
    assert!(why.contains("takes the whole drawing") && why.contains("on layer 'frame'"), "{why}");
    let (world, mut h) = doc_of(&mixed(false, false));
    cut_picks(&world, &mut h, vec![layer("cut"), layer("holes"), layer("stays")]).expect("each contour is picked");
}

/// Slits that are picked by themselves are stated runs. The outline holds them all, so it is cut.
/// A hole beside the slits does not hold them, so it asks.
#[test]
fn an_outline_that_holds_the_picked_slits_is_cut_and_a_hole_beside_them_asks() {
    let hole = square(18.0, 22.0).replace("cut", "holes");
    let (world, mut h) = dxf_doc(&(slits() + &hole));
    let with = |world: &World, name: &str| [open_runs(world), vec![layer(name)]].concat();
    let picks = with(&world, "cut");
    let p = cut_picks(&world, &mut h, picks).expect("the outline and the slits");
    assert_eq!((upright(&p).len(), cuts(&p).len()), (4, 5));
    let picks = with(&world, "holes");
    refuses("hole", cut_picks(&world, &mut h, picks));
    // One slit is not picked, so nothing states it.
    let mut picks = with(&world, "cut");
    picks.remove(0);
    refuses("slit", cut_picks(&world, &mut h, picks));
    // A line that crosses the outline is not held by it.
    let (world, mut h) = dxf_doc(&path_of(&[(30.0, 20.0), (50.0, 20.0)]));
    let picks = with(&world, "cut");
    refuses("across", cut_picks(&world, &mut h, picks));
}
