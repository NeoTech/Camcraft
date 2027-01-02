//! Pins of the pieces of a #9241 ring arc that stay arcs: the chords at
//! a vertex past the circle are not put back to lines, because a line
//! there could cut deeper than the arc of `main` (#9276, jobs `24032-1`
//! and `62512-0`). What stands beside the vertex does not count.

use super::super::super::*;
use super::super::{arcs, on, p};
use crate::machining2d::arc_proof::ProofTally;
use crate::machining2d::arc_side::{ring_arc_main::or_main, ring_fit_held};

type Ends = (Option<Point2>, Option<Point2>);

const R: f64 = 13.74;
/// Half a chord that bows 0.008 mm on the radius [`R`]: over the budget.
const BIG: f64 = 0.4689;
/// Half a chord of 0.4 mm: an edge at the 3 mm tool of these tests.
const EDGE: f64 = 0.2;

/// Half a chord with the sagitta `sag` on the offset radius of a 3 mm tool.
fn join(sag: f64) -> f64 {
    (2.0 * 1.5 * sag).sqrt()
}

/// A hollow walk about the origin on the radius [`R`] of chords with the
/// half lengths `halves`; each vertex of `moved` stands that far off the
/// circle (outward if positive).
fn walk(halves: &[f64], moved: &[(usize, f64)]) -> Vec<Point2> {
    let off = |k: usize| R + moved.iter().find(|(v, _)| *v == k).map_or(0.0, |(_, by)| *by);
    let mut t = 0.0;
    let mut run = vec![on(off(0), 0.0)];
    for (k, half) in halves.iter().enumerate() {
        t += 2.0 * (half / R).asin();
        run.push(on(off(k + 1), t));
    }
    run
}

/// The walk that the one counter-clockwise arc about `c` over `run`
/// becomes, as a word of `L` (a line) and `A` (an arc about `c`), with
/// the end of each arc; and the count of arcs put back. Area on the left.
fn read_at(run: &[Point2], c: Point2, rho: f64, ends: Ends) -> (String, Vec<Point2>, usize) {
    let arc = vec![Seg::Arc { center: c, ccw: true, to: run[run.len() - 1] }];
    let mut held = 0;
    let segs = proved(&Walk { run, side: true, sides: &[], rho, ends }, arc, &mut held, &mut |_, _| {});
    let to = segs.iter().filter_map(|s| if let Seg::Arc { center, ccw: true, to } = s { (*center == c).then_some(*to) } else { None }).collect();
    (segs.iter().map(|s| if matches!(s, Seg::Arc { .. }) { 'A' } else { 'L' }).collect(), to, held)
}

/// [`read_at`] the origin with a 3 mm tool, the walk known and an edge
/// past each end of `run`.
fn read(run: &[Point2]) -> (String, Vec<Point2>, usize) {
    let (step, n) = (2.0 * (EDGE / R).asin(), run.len() - 1);
    let last = (-run[n].x).atan2(run[n].y);
    read_at(run, p(0.0, 0.0), 1.5, (Some(on(R, -step)), Some(on(R, last + step))))
}

/// A first chord over the budget, then edges, with chord `short` (from
/// 0) of join size where one is named.
fn halves(short: Option<usize>) -> Vec<f64> {
    (0..8).map(|k| if k == 0 { BIG } else if Some(k) == short { join(0.003) } else { EDGE }).collect()
}

// The arc of job `24032-1` (wavy round boss, 1 mm tool, 2D Offset, leave
// 0) as `main` posts it, with the vertices of the walk under it. Its
// first chord bows 0.00716 mm, over the budget. Its fourth vertex stands
// 0.002135 mm past the circle and is itself 0.0021 mm past the wall,
// between chords of 0.0172 mm and 0.0021 mm (join size): the lines of
// head 785601779c cut 0.0020 mm past the wall there, the arc 0.0002 mm.
// The first chord goes back to a line; from its second vertex on, the
// arc of `main` stays.
#[test]
fn the_arc_of_job_24032_1_keeps_its_piece_round_the_vertex_past_the_circle() {
    let c = p(33.386865, -22.107716);
    let run = [p(8.156552, -7.163805), p(7.520855, -8.293278), p(6.972037, -9.375543), p(6.962153, -9.389658), p(6.964026, -9.39069)];
    let off = |q: Point2| (q.x - c.x).hypot(q.y - c.y);
    let (least, mid) = (off(run[0]).min(off(run[4])), p(0.5 * (run[0].x + run[1].x), 0.5 * (run[0].y + run[1].y)));
    assert!((off(run[3]) - least - 0.002_135).abs() < 2e-6, "the fourth vertex is {} mm past the circle", off(run[3]) - least);
    assert!((off(run[2]) - least + 0.000_645).abs() < 2e-6, "the third vertex is {} mm inside it", least - off(run[2]));
    assert!((off(run[0]) - off(mid) - 0.007_16).abs() < 1e-5, "the first chord bows {} mm", off(run[0]) - off(mid));
    let read = read_at(&run, c, 0.5, (Some(p(8.518533, -6.653612)), None));
    assert_eq!(read, ("LA".into(), vec![run[4]], 1), "one line, then the arc of main to its end; counted as put back");
}

// An arc of job `62512-0` (wavy round boss, STL, its wall leans in to
// 86 % over 1.2 mm, 4 mm tool, 2D Pocket, Offset rings, leave 0) as
// `main` posts it, clockwise, with the vertices of the walk under it.
// Its second chord bows 0.0085 mm, over the budget. Its fourth vertex is
// 0.0032 mm past the circle, between edges of 0.89 mm, with no chord of
// join size near. An edge of the offset stands past a leaning wall (the
// part is cut 1e-6 mm above the level): with the lines of head
// e0f6ff2077 the tool was 2.17e-6 mm past the wall at the point `wall`,
// where the arc is 0.0028 mm clear of it. The third and the fourth chord
// stay the arc of `main`, and at that point nothing changes.
#[test]
fn the_arc_of_job_62512_0_keeps_its_piece_on_a_leaning_wall() {
    let (c, wall) = (p(27.125278, 21.365431), p(4.872_978_866_630_28, 4.403_781_919_083_593));
    let run = [p(7.906226, 3.888963), p(7.891422, 3.906297), p(7.039519, 4.892387), p(6.486621, 5.58537), p(5.960123, 6.304385)];
    let off = |q: Point2| (q.x - c.x).hypot(q.y - c.y);
    assert!((off(run[3]) - off(run[4]) - 0.003_187).abs() < 1e-6, "the fourth vertex is {} mm past the circle", off(run[3]) - off(run[4]));
    // The tool past the wall at `wall`: on the edge of the offset, and on the arc.
    let (edge, arc) = (2.0 - seg_dist(wall, run[2], run[3]), 2.0 - (off(wall) - off(run[4])).abs());
    assert!((edge - 2.168e-6).abs() < 1e-9 && (arc + 0.002_786).abs() < 1e-6, "edge {edge}, arc {arc}");
    let segs = vec![Seg::Arc { center: c, ccw: false, to: run[4] }];
    let mut held = 0;
    let w = Walk { run: &run, side: false, sides: &[], rho: 2.0, ends: (Some(p(8.438631, 3.258307)), None) };
    let out = proved(&w, segs, &mut held, &mut |_, _| {});
    assert_eq!(held, 1, "the arc goes back in part");
    assert_eq!(out, vec![Seg::Line(vec![run[1]]), Seg::Line(vec![run[2]]), Seg::Arc { center: c, ccw: false, to: run[4] }]);
}

// A vertex 0.002 mm past the circle: the two chords at it stay one piece
// of the arc, between the vertices on the circle on each side, and every
// other chord goes back to a line. That holds with edges all round the
// vertex, and with a chord of join size anywhere near it.
#[test]
fn the_chords_at_a_vertex_past_the_circle_stay_a_piece_of_the_arc() {
    for short in [None, Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)] {
        assert_eq!(read(&walk(&halves(short), &[])), ("LLLLLLLL".into(), vec![], 1), "no vertex past the circle: lines ({short:?})");
        let run = walk(&halves(short), &[(4, 0.002)]);
        assert_eq!(read(&run), ("LLLALLL".into(), vec![run[5]], 1), "the vertex between chords 3 and 4 ({short:?} is join size)");
    }
    let run = walk(&halves(None), &[(2, 0.002), (5, 0.001)]);
    assert_eq!(read(&run), ("LALALL".into(), vec![run[3], run[6]], 1), "two vertices past the circle: two pieces");
}

// Up to 1e-6 mm (the lattice of a path coordinate) a vertex is on the
// circle, and its chords go back to lines. Each radius is read from the
// centre as the path has it, on that lattice: a piece whose end was on
// the circle of the fitted centre only was read 1.03e-6 mm farther out
// than the arc of `main` (job `71247-0`). The path has the vertices as
// they are. The other four are exact points of the circle of radius 13
// about the origin.
#[test]
fn a_vertex_is_past_the_circle_from_one_nanometre_as_the_path_has_it() {
    let (on_it, past) = (p(12.543393, 3.41516), p(12.54158, 3.421812));
    let by = |v: Point2| v.x.hypot(v.y) - 13.0;
    assert!((9.8e-7..1e-6).contains(&by(on_it)) && (1e-6..1.02e-6).contains(&by(past)), "{} and {} mm", by(on_it), by(past));
    let word = |v: Point2, c: Point2| read_at(&[p(13.0, 0.0), p(12.6, 3.2), v, p(12.48, 3.64), p(12.0, 5.0)], c, 1.5, (None, None)).0;
    assert_eq!(word(on_it, p(0.0, 0.0)), "LLLL", "on the circle");
    assert_eq!(word(past, p(0.0, 0.0)), "LAL", "past it");
    // From the centre as given the vertex would be 1.1e-6 mm past the circle.
    assert_eq!(word(on_it, p(0.0, -4.9e-7)), "LLLL", "the centre between two points of the lattice");
    assert_eq!(word(p(on_it.x + 3e-7, on_it.y + 3e-7), p(0.0, 0.0)), "LAL", "a vertex between two points of the lattice is read as it is");
}

// Two neighbouring vertices past the circle, beside a chord of join size
// (0.002 mm and 0.0005 mm; the shape of job `noise266-0`): one piece
// from the last vertex on the circle before them to the first one after
// them. A piece never ends on a vertex past the circle: from such an end
// the control would read another radius than that of `main`.
//
// The chord between the two can be one that is not read (the area on its
// other side, and it lies outside the circle). It is in the piece all
// the same: without it the first piece would end on the first of the two.
#[test]
fn a_piece_runs_on_past_a_second_vertex_past_the_circle() {
    let run = walk(&halves(Some(2)), &[(4, 0.002), (5, 0.0005)]);
    assert_eq!(read(&run), ("LLLALL".into(), vec![run[6]], 1), "from vertex 3 to vertex 6");
    let run = walk(&halves(Some(2)), &[(4, 0.0005), (5, 0.002)]);
    assert_eq!(read(&run), ("LLLALL".into(), vec![run[6]], 1), "the farther one is the second");
    let run = walk(&halves(None), &[(4, 0.002), (5, 0.002)]);
    let mut sides = [None; 8];
    sides[4] = Some(false);
    let mut held = 0;
    let w = Walk { run: &run, side: true, sides: &sides, rho: 1.5, ends: (None, None) };
    let out = proved(&w, vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[8] }], &mut held, &mut |_, _| {});
    let arcs: Vec<Point2> = out.iter().filter_map(|s| if let Seg::Arc { to, .. } = s { Some(*to) } else { None }).collect();
    assert_eq!((held, out.len(), arcs), (1, 6, vec![run[6]]), "the chord between them is not read: {out:?}");
}

// A piece of the arc must end on a vertex of the circle. A vertex inside
// the circle (0.001 mm here) beside the vertex that is past it is no
// such end: the piece grows to the next vertex on the circle, each way.
// The arc's own end ends a piece.
#[test]
fn a_piece_grows_to_the_next_vertex_on_the_circle() {
    let run = walk(&halves(Some(3)), &[(3, -0.001), (4, 0.002)]);
    assert_eq!(read(&run), ("LLALLL".into(), vec![run[5]], 1), "from the third vertex, past the one inside the circle");
    let run = walk(&halves(Some(3)), &[(4, 0.002), (5, -0.001)]);
    assert_eq!(read(&run), ("LLLALL".into(), vec![run[6]], 1), "to the seventh vertex, past the one inside the circle");
    let run = walk(&halves(Some(6)), &[(7, 0.002)]);
    assert_eq!(read(&run), ("LLLLLLA".into(), vec![run[8]], 1), "to the arc's end");
    // Past two vertices inside the circle, each way.
    let run = walk(&halves(None), &[(2, -0.001), (3, -0.001), (4, 0.002)]);
    assert_eq!(read(&run), ("LALLL".into(), vec![run[5]], 1), "from the second vertex");
    let run = walk(&halves(None), &[(4, 0.002), (5, -0.001), (6, -0.001)]);
    assert_eq!(read(&run), ("LLLAL".into(), vec![run[7]], 1), "to the eighth vertex");
}

// The arc's own end can be the vertex past the circle: the end with the
// larger radius, read from the smaller one. Its chord stays a piece, at
// the last chord and at the first.
#[test]
fn an_end_of_the_arc_past_the_circle_keeps_its_chord() {
    let run = walk(&halves(Some(7)), &[(8, 0.002)]);
    assert_eq!(read(&run), ("LLLLLLLA".into(), vec![run[8]], 1), "the last vertex is 0.002 mm farther out than the first");
    let mut first: Vec<f64> = halves(Some(1));
    first.swap(0, 3);
    for past in [0.002, 1.5e-6] {
        let run = walk(&first, &[(0, past)]);
        assert_eq!(read(&run), ("ALLLLLLL".into(), vec![run[1]], 1), "the first vertex is {past} mm farther out than the last");
    }
    let run = walk(&first, &[(0, 0.002), (1, -0.001)]);
    assert_eq!(read(&run), ("ALLLLLL".into(), vec![run[2]], 1), "and the second is inside the circle");
}

// Lines take the bow away only where each chord over the budget is one
// of them. The first chord here is the one over the budget: with its
// second vertex past the circle, or with the piece of the third vertex
// grown over it, the whole arc stays as on main.
#[test]
fn an_arc_stays_whole_where_a_chord_over_the_budget_is_in_a_piece() {
    let run = walk(&halves(Some(2)), &[(2, 0.002)]);
    assert_eq!(read(&run), ("LALLLLL".into(), vec![run[3]], 1), "control: the piece starts after the first chord");
    for moved in [vec![(1, 0.002)], vec![(1, -0.001), (2, 0.002)]] {
        let run = walk(&halves(Some(2)), &moved);
        assert_eq!(read(&run), ("A".into(), vec![run[8]], 0), "{moved:?}");
    }
}

// A chord is over the budget by its bow and its own depth as a chord of a
// round join together, and such a chord in a piece keeps the whole arc
// too: here the first chord bows 0.0020 mm and is 0.0055 mm deep at a
// 10 mm tool. The last chord is over the budget by its bow and would go
// back.
#[test]
fn a_join_chord_over_the_budget_in_a_piece_keeps_the_whole_arc() {
    let first = (2.0_f64 * 5.0 * 0.0055).sqrt();
    let word = |moved: &[(usize, f64)]| read_at(&walk(&[first, EDGE, EDGE, BIG], moved), p(0.0, 0.0), 5.0, (None, None)).0;
    assert_eq!(word(&[]), "LLLL", "control: no vertex past the circle");
    assert_eq!(word(&[(1, 0.0003)]), "A", "the vertex after the first chord is 0.0003 mm past it");
}

// The walk past the ends of the run does not count for a piece: known or
// not, an edge or of join size, the vertex past the circle keeps its two
// chords (its one chord at the arc's own end).
#[test]
fn the_walk_past_the_ends_of_the_run_does_not_move_a_piece() {
    let step = |half: f64| 2.0 * (half / R).asin();
    for (halves, moved, word) in [
        ([BIG, EDGE, EDGE, EDGE], 3, "LLA"),
        ([BIG, EDGE, EDGE, EDGE], 4, "LLLA"),
        ([EDGE, EDGE, EDGE, BIG], 1, "ALL"),
        ([EDGE, EDGE, EDGE, BIG], 0, "ALLL"),
    ] {
        let run = walk(&halves, &[(moved, 0.002)]);
        let last = (-run[4].x).atan2(run[4].y);
        for half in [None, Some(EDGE), Some(join(0.003))] {
            let ends = (half.map(|h| on(R, -step(h))), half.map(|h| on(R, last + step(h))));
            assert_eq!(read_at(&run, p(0.0, 0.0), 1.5, ends).0, word, "vertex {moved}, {half:?} past the ends");
        }
    }
}

// A chord that lies past the circle keeps the whole arc: two vertices in
// a row 0.004 mm past the circle, with a chord between them that is
// 0.0025 mm outside it. (One such vertex keeps its two chords only.)
#[test]
fn a_chord_past_the_circle_keeps_the_whole_arc_between_edges_too() {
    let run = walk(&halves(None), &[(3, 0.004), (4, 0.004)]);
    assert_eq!(read(&run), ("A".into(), vec![run[8]], 0));
    let run = walk(&halves(None), &[(3, 0.004)]);
    assert_eq!(read(&run).0, "LLALLLL", "control: one vertex 0.004 mm past the circle");
}

// The arc note counts an arc that went back to lines once, and its
// pieces are no fitted arcs of their own: 12 arcs that stay, 2 that went
// back and left 3 pieces between them are 14 fitted arcs. (The count of
// the pieces by the fit is pinned below, and by the job of the issue in
// `crates/app/tests/pocket2d_ring_arc_reading.rs`.)
#[test]
fn the_pieces_of_a_walked_arc_are_no_fitted_arcs_of_their_own() {
    let tally = ProofTally { arcs: 15, refused: 2, pieces: 3, ..ProofTally::default() };
    let Some(note) = tally.note() else { panic!("no note") };
    assert!(note.contains("of 14 fitted arcs, 2 could not be proved"), "{note}");
}

// An arc that goes back in part counts as one that went back, so its path
// is made a second time with the fit of `main` (`ring_arc_main`). The
// walk has one arc, with one piece that stays: a count that leaves such
// an arc out would find nothing to compare with `main`.
#[test]
fn a_path_with_an_arc_that_goes_back_in_part_is_made_twice() {
    let mut pass = walk(&halves(None), &[(4, 0.002)]);
    let Ok(area) = crate::geo2d::Loop::new(pass.clone()).and_then(|l| crate::geo2d::Region::new(vec![l])) else { panic!("region") };
    pass.push(pass[0]);
    let runs = std::cell::RefCell::new(Vec::new());
    let path = or_main(|| {
        let mut tally = ProofTally::default();
        let segs = ring_fit_held(&pass, 0.01, &area, (3.0, 0.0), &mut tally, &mut |_, _| {});
        runs.borrow_mut().push((arcs(&segs), tally.refused, tally.pieces));
        let mut b = crate::cl::PathBuilder::new(crate::geometry::Point3::new(pass[0].x, pass[0].y, -1.0));
        crate::machining2d::push_segs(&mut b, &segs, -1.0, 600.0);
        Ok(b.finish())
    });
    assert_eq!(runs.into_inner(), [(1, 1, 1), (1, 0, 0)], "a piece that stays of an arc that went back; the arc");
    assert!(path.is_ok_and(|t| t.arc_count() == 1 && t.len() > 1), "the path with lines round the piece");
}

// The point before a run is read where the run starts at the pass's
// second point too. The first chord of the arc here is of join size: over
// the budget as a chord of a round join, under it as an edge. It is an
// edge where the pass turns toward the area at its start, and a join
// chord where it turns toward the wall there.
#[test]
fn the_first_point_of_a_pass_is_read_before_an_arc_that_starts_at_the_second() {
    let held = |first: Point2| {
        let mut pass = vec![first, p(4.0, 0.0)];
        let mut t = 0.0;
        for half in [0.13, EDGE, EDGE, EDGE, EDGE, EDGE, EDGE, EDGE, EDGE] {
            t += 2.0 * (half / 4.0_f64).asin();
            pass.push(p(4.0 * t.cos(), 4.0 * t.sin()));
        }
        // The area is the sector of the arc.
        let sector = [&[p(0.0, 0.0)], &pass[1..]].concat();
        let Ok(area) = crate::geo2d::Loop::new(sector).and_then(|l| crate::geo2d::Region::new(vec![l])) else { panic!("region") };
        let mut tally = ProofTally::default();
        let segs = ring_fit_held(&pass, 0.01, &area, (3.0, 0.0), &mut tally, &mut |_, _| {});
        (segs.len(), arcs(&segs), tally.refused)
    };
    assert_eq!(held(p(2.0, -1.0)), (2, 1, 0), "a turn toward the area: a line, and the arc");
    assert_eq!(held(p(4.6, -1.0)), (10, 0, 1), "a turn toward the wall: lines");
}

// Only a closed pass runs on past its ends. An open pass on a hollow of
// radius 4 mm, one end chord of 0.26 mm (join size, 0.0077 mm with its
// bow) and the others edges: what comes past that end is not known, so
// the chord is read as one of a round join and its arc goes back. With
// the pass's other end in place of the unknown point it would stay.
#[test]
fn an_open_pass_does_not_run_on_past_its_ends() {
    let at = |t: f64| p(4.0 * t.cos(), 4.0 * t.sin());
    let turn = |half: f64| 2.0 * (half / 4.0).asin();
    let held = |halves: &[f64]| {
        let mut t = 0.0;
        let mut pass = vec![at(0.0)];
        for h in halves {
            t += turn(*h);
            pass.push(at(t));
        }
        let Ok(area) = crate::geo2d::Loop::new(pass.clone()).and_then(|l| crate::geo2d::Region::new(vec![l])) else { panic!("region") };
        let mut tally = ProofTally::default();
        let segs = ring_fit_held(&pass, 0.01, &area, (3.0, 0.0), &mut tally, &mut |_, _| {});
        (arcs(&segs), tally.refused)
    };
    let mut halves = [EDGE; 12];
    assert_eq!(held(&halves), (1, 0), "control: edges only, the arc stays");
    halves[11] = 0.13;
    assert_eq!(held(&halves), (0, 1), "the last chord");
    halves[11] = EDGE;
    halves[0] = 0.13;
    assert_eq!(held(&halves), (0, 1), "the first chord");
}
