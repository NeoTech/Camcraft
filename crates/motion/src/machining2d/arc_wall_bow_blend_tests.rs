//! Pins of #9241 where the walk is rounded (`blend_turns`): a vertex of
//! an arc that went back to lines is no corner where the fit had none,
//! so no corner arc stands there; and the pocket emitter hands the tool's
//! diameter and the held arcs on.

use std::cell::RefCell;

use super::super::{arcs, out, p, ring};
use crate::cl::{PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::links::Links;
use crate::machining2d::arc_proof::ProofTally;
use crate::machining2d::arc_side::{ring_fit, ring_fit_held, ring_fit_rounded};
use crate::machining2d::arcs::Seg;
use crate::machining2d::fillet::Legal;
use crate::machining2d::fillet_tally::Fitted;
use crate::machining2d::pocket::{PocketParams, PocketStrategy};
use crate::machining2d::{arc_side::ring_arc_main::emit_pocket_passes, pocket_emit::PocketWalks};
use crate::machining3d::LevelSeam;

/// The vertices that `ring_fit_held` names as no corners, those it names
/// as corners of the fit, and the walk.
fn held(pass: &[Point2], area: &Region, leave: f64) -> (Vec<Point2>, Vec<Point2>, Vec<Seg>) {
    let named = RefCell::new((Vec::new(), Vec::new()));
    let segs = ring_fit_held(pass, 0.01, area, (3.0, leave), &mut ProofTally::default(), &mut |k, f| match f {
        Fitted::NoCorner => named.borrow_mut().0.push(pass[k]),
        Fitted::Joint(..) => named.borrow_mut().1.push(pass[k]),
    });
    let (inner, corners) = named.into_inner();
    (inner, corners, segs)
}

// Each arc of the coarse round ring goes back to lines. The ring had no
// corner as fitted, so every vertex of it is named: those inside an arc,
// those where one arc ran on into the next, and the seam.
#[test]
fn every_vertex_of_a_round_ring_that_is_walked_is_no_corner() {
    let (pass, area) = ring(99);
    let (inner, corners, segs) = held(&pass, &area, 0.0);
    assert_eq!((arcs(&segs), corners.len()), (0, 0), "control: each arc is held, and the ring has no corner");
    for (k, v) in pass.iter().enumerate() {
        assert!(inner.contains(v), "vertex {k} of 99");
    }
    let at_leave = held(&pass, &area, 0.02);
    assert!(at_leave.0.is_empty() && at_leave.1.is_empty(), "nothing is held at a leave that holds the bow");
}

// Where the fit had a corner, the corner stays one: the coarse ring cut
// by a chord has two corners of about 90 degrees, each an end of an arc
// that is walked. Those two are not named; every other vertex is.
#[test]
fn an_end_of_a_walked_arc_that_was_a_corner_stays_a_corner() {
    let (round, _) = ring(99);
    // The quarter from +X to +Y, then straight back along the chord.
    let mut pass: Vec<Point2> = round[..=25].to_vec();
    pass.push(pass[0]);
    let Ok(l) = Loop::new(pass[..26].to_vec()) else { panic!("loop") };
    let Ok(area) = Region::new(vec![l]) else { panic!("region") };
    let (inner, corners, segs) = held(&pass, &area, 0.0);
    assert_eq!(arcs(&segs), 0, "control: each arc is held: {segs:?}");
    assert!(!inner.contains(&pass[0]) && !inner.contains(&pass[25]), "the two corners");
    assert_eq!(corners, [pass[0], pass[26], pass[25]], "named as the corners that the fit had: the seam at its two indexes, and the end of the ring");
    for (k, v) in pass.iter().enumerate().take(25).skip(1) {
        assert!(inner.contains(v), "vertex {k}");
    }
}

fn params(diameter: f64, leave: f64, blend: bool) -> PocketParams {
    PocketParams {
        tool_diameter: diameter,
        stepover: 1.0,
        stock_to_leave: leave,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 20.0,
        bottom_z: 18.0,
        stepdown: 2.0,
        feed: 2400.0,
        plunge_feed: 500.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.25,
        blend_turns: blend,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

/// `pass` posted by the pocket emitter as an Offset ring in `area`, after
/// a first pass of one short line in the middle of it.
fn emit(pass: &[Point2], area: &Region, pp: &PocketParams) -> Toolpath {
    emit_in(pass, area, pp, None)
}

/// [`emit`] with a cleared entry area: the first point of each pass is
/// then an approach, and the fit starts at the second.
fn emit_in(pass: &[Point2], area: &Region, pp: &PocketParams, entry_area: Option<&Region>) -> Toolpath {
    emit_all(vec![pass.to_vec()], area, pp, entry_area, None)
}

/// [`emit_in`] with each of `rings` as a pass of its own.
/// With `once`, the crossing law is held on the walks, and `once` says
/// whether the emitter runs by itself (not under `ring_arc_main::or_main`).
fn emit_all(rings: Vec<Vec<Point2>>, area: &Region, pp: &PocketParams, entry_area: Option<&Region>, once: Option<bool>) -> Toolpath {
    let mut passes = vec![vec![p(4.0, 4.0), p(5.0, 4.0)]];
    passes.extend(rings);
    let walks = PocketWalks {
        center: area,
        entry_area,
        links_center: area,
        strategy: PocketStrategy::OffsetRings,
        passes,
        room: None,
        joins: Vec::new(),
        feed_scales: Vec::new(),
        hold_crossings: once.is_some(),
        holes: &[],
        corner_reliefs: &[],
        cleared_links: false,
        ring_links: None,
        air: None,
        seam: LevelSeam::default(),
        stock_footprint: None,
        blend_stock: pp.blend_turns.then_some(area),
    };
    let b = PathBuilder::approached(Point3::new(4.0, 4.0, pp.clearance_z));
    let Ok(path) = (if once == Some(true) { crate::machining2d::pocket_emit::emit_passes_once(b, pp, walks) } else { emit_pocket_passes(b, pp, walks) }) else {
        panic!("emit_pocket_passes")
    };
    path
}

fn arc_moves(path: &Toolpath) -> usize {
    path.moves.iter().filter(|m| m.arc.is_some()).count()
}

fn note<'a>(path: &'a Toolpath, word: &str) -> Option<&'a String> {
    path.notes.iter().find(|n| n.contains(word))
}

// The pocket emitter with blended turns: the coarse round ring is walked
// vertex by vertex, as with the turns not blended. Its chords turn by
// 3.6 degrees, which is a corner to the rounding (from 0.5 degrees), and
// a corner arc at each would leave the stock of 99 fillets where the
// fitted arcs left none. No corner is counted either: the ring had none.
#[test]
fn a_blended_ring_keeps_the_vertices_of_its_walked_arcs() {
    let (pass, area) = ring(99);
    let sharp = emit(&pass, &area, &params(3.0, 0.0, false));
    let blended = emit(&pass, &area, &params(3.0, 0.0, true));
    assert_eq!((arc_moves(&sharp), arc_moves(&blended)), (0, 0), "no arc: {:?}", blended.notes);
    assert_eq!(blended.moves, sharp.moves, "the same walk with the turns blended");
    for path in [&sharp, &blended] {
        let n = note(path, "could not be proved inside the cutter-centre area");
        assert!(n.is_some_and(|n| n.contains(" fitted arcs, ") && !n.contains(", 0 could not")), "{:?}", path.notes);
    }
    assert_eq!(note(&blended, "turn blends"), None, "no corner of the ring is counted");
    // A leave that holds the bow: arcs all round, blended or not.
    let kept = emit(&pass, &area, &params(3.0, 0.02, true));
    assert!(arc_moves(&kept) >= 2 && note(&kept, "could not be proved").is_none(), "{:?}", kept.notes);
}

// A corner of a walked arc that the fit had as a corner is still one to
// the rounding: the quarter ring closed by its two radii has three
// corners. The two on the ring are ends of walked arcs, and the third is
// the seam. With the turns blended the three are judged and counted as
// before (here the fillet law keeps them sharp, as on the walk of an
// arc that is not held); no other vertex of the ring is counted.
#[test]
fn a_blended_walk_still_judges_the_true_corners_of_a_walked_arc() {
    let (round, _) = ring(99);
    let mut pass = vec![p(0.0, 0.0)];
    pass.extend_from_slice(&round[..=25]);
    pass.push(p(0.0, 0.0));
    let Ok(l) = Loop::new(pass[..27].to_vec()) else { panic!("loop") };
    let Ok(area) = Region::new(vec![l]) else { panic!("region") };
    let blended = emit(&pass, &area, &params(3.0, 0.0, true));
    assert!(note(&blended, ", 1 could not be proved inside the cutter-centre area").is_some(), "{:?}", blended.notes);
    let counted: Vec<&String> = blended.notes.iter().filter(|n| n.starts_with("turn blends")).collect();
    assert!(!counted.is_empty() && counted.iter().all(|n| n.contains(" of 3 pass corner(s) ")), "three corners: {counted:?}");
    // The same walk at a leave that holds the bow has the same three.
    let kept = emit(&pass, &area, &params(3.0, 0.02, true));
    let counted: Vec<&String> = kept.notes.iter().filter(|n| n.starts_with("turn blends")).collect();
    assert!(!counted.is_empty() && counted.iter().all(|n| n.contains(" of 3 pass corner(s) ")), "as with the arc: {counted:?}");
}

// The keep-out pocket rounds its walk at once (`ring_fit_rounded`): the
// same vertices stay sharp there, and the held arcs are counted with the
// fitted ones, so that its path has the arc note too.
#[test]
fn the_keep_out_walk_keeps_the_same_vertices_and_counts_its_arcs() {
    let (pass, area) = ring(99);
    let legal = Legal { region: &area, inside: true, air_left: None };
    let fitted = arcs(&ring_fit(&pass, 0.01, &area, (3.0, 0.3), &mut ProofTally::default()));
    let mut tally = ProofTally::default();
    let (walk, t) = ring_fit_rounded(&pass, 0.01, (3.0, 0.0), (1.5, &legal), &mut tally);
    assert_eq!((arcs(&walk), tally.refused, tally.arcs), (0, fitted, 0), "each arc is walked and counted");
    assert_eq!((t.corners, t.rounded), (0, 0), "no corner of the ring is counted");
    let mut tally = ProofTally::default();
    let (walk, _) = ring_fit_rounded(&pass, 0.01, (3.0, 0.02), (1.5, &legal), &mut tally);
    assert_eq!((arcs(&walk), tally.refused, tally.arcs), (fitted, 0, fitted), "a leave that holds the bow");
}

// The emitter hands on the tool's diameter, not its radius: the notched
// ring of `the_join_radius_is_the_tool_radius_plus_the_leave` holds the
// arc on each side of its notch at a 38 mm tool (join radius 19), and
// none at a 36 mm tool. At half of 38 mm the chords would read as edges.
#[test]
fn the_pocket_emitter_reads_the_join_at_the_tool_radius() {
    let (mut pass, _) = ring(120);
    pass[60] = out(pass[60], 0.06);
    let Ok(l) = Loop::new(pass[..120].to_vec()) else { panic!("loop") };
    let Ok(area) = Region::new(vec![l]) else { panic!("region") };
    let wide = emit(&pass, &area, &params(38.0, 0.0, false));
    assert!(note(&wide, ", 2 could not be proved inside the cutter-centre area").is_some(), "{:?}", wide.notes);
    let narrow = emit(&pass, &area, &params(36.0, 0.0, false));
    assert_eq!(note(&narrow, "could not be proved"), None, "{:?}", narrow.notes);
}

// Behind an approach line the fit starts at the ring's first vertex and
// reads it as the ring's seam, which has no corner. The walk has one
// there: the approach arrives across the ring. It is judged as any
// corner, as on a ring whose arcs are kept.
#[test]
fn the_vertex_where_an_approach_line_meets_a_walked_ring_is_still_a_corner() {
    let (round, area) = ring(99);
    let mut pass = vec![p(10.0, 0.0)];
    pass.extend_from_slice(&round);
    for leave in [0.0, 0.02] {
        let path = emit_in(&pass, &area, &params(3.0, leave, true), Some(&area));
        let counted: Vec<&String> = path.notes.iter().filter(|n| n.starts_with("turn blends")).collect();
        assert!(counted.len() == 1 && counted[0].contains(" of 1 pass corner(s) "), "leave {leave}: {counted:?}");
        assert_eq!(note(&path, "could not be proved").is_some(), leave < 0.02, "leave {leave}: {:?}", path.notes);
    }
}

// A pass can visit one point twice. Here it walks half the ring, leaves
// its last vertex, comes back to it on a spur and leaves it again. The
// fillet law refuses the corner of the first visit (the end of a walked
// arc) and rounds the one of the second, as where every arc is kept.
#[test]
fn a_vertex_that_the_pass_visits_twice_is_named_by_visit() {
    let (round, area) = ring(99);
    let mut pass = round[..=50].to_vec();
    pass.extend([p(-10.0, -2.0), round[50], p(-10.0, 4.0)]);
    let turns = |leave: f64| -> Vec<String> {
        let path = emit(&pass, &area, &params(3.0, leave, true));
        assert_eq!(note(&path, "could not be proved").is_some(), leave < 0.02, "leave {leave}: {:?}", path.notes);
        path.notes.iter().filter(|n| n.starts_with("turn blends")).cloned().collect()
    };
    let kept = turns(0.02);
    assert!(kept.iter().any(|n| n.contains("rounded")) && kept.len() > 1, "control: one corner rounds and one is refused: {kept:?}");
    assert_eq!(turns(0.0), kept, "the walked arcs change no verdict");
}

/// The fillet notes of `rings` at a leave that walks the arcs past the
/// wall and at one that keeps every arc: the same, word for word.
fn same_turns(rings: &[Vec<Point2>], area: &Region, entry_area: Option<&Region>) -> Vec<String> {
    let turns = |leave: f64| -> Vec<String> {
        let path = emit_all(rings.to_vec(), area, &params(3.0, leave, true), entry_area, None);
        assert_eq!(note(&path, "could not be proved").is_some(), leave < 0.02, "leave {leave}: {:?}", path.notes);
        path.notes.iter().filter(|n| n.starts_with("turn blends")).cloned().collect()
    };
    let kept = turns(0.02);
    assert_eq!(turns(0.0), kept, "the walked arcs change no verdict");
    kept
}

// The second visit can be the end of the walked arc: the pass of
// `a_vertex_that_the_pass_visits_twice_is_named_by_visit` walked the
// other way. The joints of the fit are found by visit too.
#[test]
fn the_second_visit_of_a_vertex_can_be_the_end_of_a_walked_arc() {
    let (round, area) = ring(99);
    let mut pass = vec![p(-10.0, 4.0), round[50], p(-10.0, -2.0)];
    pass.extend(round[..=50].iter().rev());
    let kept = same_turns(&[pass], &area, None);
    assert!(kept.iter().any(|n| n.contains("rounded")) && kept.len() > 1, "control: one corner rounds and one is refused: {kept:?}");
}

// Behind an approach line the names stand one vertex on: the quarter
// ring closed by its chord has its corners at the two ends of the chord,
// and no other vertex of it is counted.
#[test]
fn behind_an_approach_line_each_vertex_keeps_its_own_name() {
    let (round, area) = ring(99);
    let mut pass = vec![p(2.0, 2.0)];
    pass.extend_from_slice(&round[..=25]);
    pass.push(round[0]);
    let kept = same_turns(&[pass], &area, Some(&area));
    assert!(!kept.is_empty(), "control: the corners of the quarter are counted");
}

// Two passes keep their names apart: vertex 20 is inside a walked arc
// on the first pass and the corner at the end of one on the second.
#[test]
fn two_passes_keep_the_names_of_their_vertices_apart() {
    let (round, area) = ring(99);
    let first = round[..=40].to_vec();
    let mut second = round[60..=80].to_vec();
    second.push(p(0.0, 0.0));
    let alone = same_turns(std::slice::from_ref(&second), &area, None);
    let both = same_turns(&[first, second], &area, None);
    assert!(!alone.is_empty(), "control: the corner of the second pass is counted");
    assert_eq!(both, alone, "the first pass adds no corner and takes none");
}

// The keep-out walk finds a vertex by visit too (the pass of
// `a_vertex_that_the_pass_visits_twice_is_named_by_visit`).
#[test]
fn the_keep_out_walk_names_a_vertex_by_visit() {
    let (round, area) = ring(99);
    let mut pass = round[..=50].to_vec();
    pass.extend([p(-10.0, -2.0), round[50], p(-10.0, 4.0)]);
    let legal = Legal { region: &area, inside: true, air_left: None };
    let count = |leave: f64| {
        let mut tally = ProofTally::default();
        let (_, t) = ring_fit_rounded(&pass, 0.01, (3.0, leave), (1.5, &legal), &mut tally);
        assert_eq!(tally.refused > 0, leave < 0.02, "leave {leave}");
        (t.corners, t.rounded)
    };
    let kept = count(0.02);
    assert!(kept.1 > 0 && kept.0 > kept.1, "control: one corner rounds and one is refused: {kept:?}");
    assert_eq!(count(0.0), kept, "the walked arcs change no verdict");
}

// The keep-out walk's cursor starts on the pass's first vertex, so the
// vertex at index 1 is found there and not at its second visit. Here
// index 1 is a true corner (a line into a spur) and its second visit,
// index 3, is the start of a walked arc.
#[test]
fn the_keep_out_walk_finds_the_vertex_at_index_one() {
    let (round, area) = ring(99);
    let mut pass = vec![round[49], round[50], p(-10.0, -2.0)];
    pass.extend_from_slice(&round[50..=90]);
    let legal = Legal { region: &area, inside: true, air_left: None };
    let count = |leave: f64| {
        let mut tally = ProofTally::default();
        let (_, t) = ring_fit_rounded(&pass, 0.01, (3.0, leave), (1.5, &legal), &mut tally);
        assert_eq!(tally.refused > 0, leave < 0.02, "leave {leave}");
        (t.corners, t.rounded, t.blocked)
    };
    let kept = count(0.02);
    assert!(kept.0 > 0, "control: the corner at index 1 is counted: {kept:?}");
    assert_eq!(count(0.0), kept, "the walked arc changes no verdict");
}

// The seam of a closed pass is one vertex at index 0 and at the last
// index. Here the arc that leaves it is walked and the one that arrives
// is kept (finer chords): the seam is no corner, as where both are kept.
#[test]
fn the_seam_of_a_closed_pass_is_named_at_both_its_indexes() {
    let (coarse, area) = ring(99);
    let (fine, _) = ring(396);
    let mut pass = coarse[..=50].to_vec();
    pass.extend_from_slice(&fine[201..]);
    assert_eq!(pass.first(), pass.last(), "control: closed");
    // And the other way round: the arc that arrives is the walked one.
    let mut back = fine[..=200].to_vec();
    back.extend_from_slice(&coarse[51..]);
    assert_eq!(back.first(), back.last(), "control: closed");
    for pass in [pass, back] {
        let walked = emit(&pass, &area, &params(3.0, 0.0, true));
        assert!(arc_moves(&walked) > 0 && note(&walked, "could not be proved").is_some(), "control: arcs kept and arcs walked: {:?}", walked.notes);
        same_turns(&[pass], &area, None);
    }
}

// #9276: where the crossing law acts. A ring on a round wall of 80 chords,
// radius 10, bows 0.0077 mm: the emitter by itself walks each of its arcs.
// A straight pass crosses the ring at the same depth. With the fit of
// `main` the crossing law gives up the arc that the pass crosses, and
// keeps the others; on the walked ring it has no arc to read. The path
// with lines is then still `main` but for arcs cut as their own lines:
// where the law gave the arc up, both have the same chords. It is posted.
#[test]
fn a_path_that_the_crossing_law_acts_on_can_keep_its_lines() {
    let mut round: Vec<Point2> = (0..80).map(|k| std::f64::consts::TAU * k as f64 / 80.0).map(|t| p(10.0 * t.cos(), 10.0 * t.sin())).collect();
    let Ok(area) = Loop::new(round.clone()).and_then(|l| Region::new(vec![l])) else { panic!("region") };
    round.push(round[0]);
    let rings = vec![round, vec![p(0.0, 1.0), p(10.5, 1.0)]];
    let main = emit_all(rings.clone(), &area, &params(3.0, 0.3, false), None, Some(false));
    assert!(arc_moves(&main) >= 2 && note(&main, "1 would cross another feed").is_some(), "control: at a leave of 0.3 mm nothing is read, and the law gives one arc up: {:?}", main.notes);
    let path = emit_all(rings.clone(), &area, &params(3.0, 0.0, false), None, Some(false));
    let alone = emit_all(rings, &area, &params(3.0, 0.0, false), None, Some(true));
    assert_eq!(arc_moves(&path), 0, "the ring is walked: {:?}", path.notes);
    assert_eq!(path, alone, "as the emitter by itself walks it");
}
