//! Pins of the #9241 bound on a ring arc's depth past the wall. Each
//! bound is pinned by a pair of fixed numbers on its two sides.

use super::super::ring_fit;
use super::*;
use crate::geo2d::{Loop, Region};
use crate::machining2d::arc_proof::ProofTally;
#[path = "arc_wall_bow_vertex_tests.rs"]
mod vertex;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// The point at the angle `t` from the +Y axis, toward -X, on the circle
/// of radius `r` about the origin: a rising `t` walks counter-clockwise.
fn on(r: f64, t: f64) -> Point2 {
    p(-r * t.sin(), r * t.cos())
}

/// The radius of the circle that bows `bow` past a chord `2 * half` long,
/// and half the angle of that chord.
fn circle(half: f64, bow: f64) -> (f64, f64) {
    let r = (half * half + bow * bow) / (2.0 * bow);
    (r, (half / r).asin())
}

/// A run of `n` such chords on a circle about the origin, walked
/// counter-clockwise, and the points of the same circle before and after
/// it (a walk that turns toward the centre all the way).
fn hollow(n: usize, half: f64, bow: f64) -> (Vec<Point2>, (Option<Point2>, Option<Point2>)) {
    let (r, h) = circle(half, bow);
    let at = |k: f64| on(r, 2.0 * h * k);
    ((0..=n).map(|k| at(k as f64)).collect(), (Some(at(-1.0)), Some(at(n as f64 + 1.0))))
}

/// `q` moved `by` away from the origin.
fn out(q: Point2, by: f64) -> Point2 {
    let r = q.x.hypot(q.y);
    p(q.x * (r + by) / r, q.y * (r + by) / r)
}

/// A point before `run` from which the walk turns by `t` to the right at
/// `run[0]`: toward the wall, with the area on the left.
fn turned(run: &[Point2], t: f64) -> Option<Point2> {
    let (dx, dy) = (run[1].x - run[0].x, run[1].y - run[0].y);
    Some(p(run[0].x - (dx * t.cos() - dy * t.sin()), run[0].y - (dx * t.sin() + dy * t.cos())))
}

/// One counter-clockwise arc about the origin over the whole of `run`.
fn arc_over(run: &[Point2]) -> Vec<Seg> {
    vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[run.len() - 1] }]
}

/// The offset radius of a 3 mm tool, and of a 12 mm tool.
const SMALL: f64 = 1.5;
const LARGE: f64 = 6.0;

/// [`super::proved`] of `run` with the area left of travel when `side`
/// and no chord with a side of its own; and the count of held arcs.
fn read(run: &[Point2], segs: Vec<Seg>, (side, rho): (bool, f64), ends: (Option<Point2>, Option<Point2>)) -> (Vec<Seg>, usize) {
    let mut held = 0;
    let out = proved(&Walk { run, side, sides: &[], rho, ends }, segs, &mut held, &mut |_, _| {});
    (out, held)
}

/// Whether the one arc over `run` stays.
fn stays(run: &[Point2], side: (bool, f64), ends: (Option<Point2>, Option<Point2>)) -> bool {
    matches!(read(run, arc_over(run), side, ends).0[..], [Seg::Arc { .. }])
}

fn lines(run: &[Point2]) -> Vec<Seg> {
    run[1..].iter().map(|q| Seg::Line(vec![*q])).collect()
}

// A hollow of the wall (the centre on the area's side, every turn toward
// the area): the arc bows off its chords by their sagitta. 0.0069 mm
// stays an arc; 0.0071 mm goes back to its lines, and is counted.
#[test]
fn a_hollow_arc_is_held_past_seven_microns_of_bow() {
    for (bow, kept) in [(0.002, true), (0.0069, true), (0.0071, false), (0.0091, false)] {
        let (run, ends) = hollow(2, 0.5, bow);
        let (segs, held) = read(&run, arc_over(&run), (true, SMALL), ends);
        assert_eq!(matches!(segs[..], [Seg::Arc { .. }]), kept, "bow {bow}: {segs:?}");
        assert_eq!(held, usize::from(!kept), "bow {bow}");
        if !kept {
            assert_eq!(segs, lines(&run), "the lines of its own vertices");
        }
    }
}

// The same run mirrored (clockwise, the area on the right) reads alike.
// With the centre on the wall's side the arc stands off its chords away
// from the wall, and lines would cut deeper than it does: it stays.
#[test]
fn the_side_of_the_area_is_read_not_the_turn_direction() {
    let (run, ends) = hollow(2, 0.5, 0.0091);
    let flip = |q: Point2| p(-q.x, q.y);
    let mirror: Vec<Point2> = run.iter().map(|q| flip(*q)).collect();
    let arc = || vec![Seg::Arc { center: p(0.0, 0.0), ccw: false, to: mirror[2] }];
    let ends_m = (ends.0.map(flip), ends.1.map(flip));
    assert_eq!(read(&mirror, arc(), (false, SMALL), ends_m).1, 1, "a hollow arc 0.0091 mm past its chords is held on either hand");
    assert_eq!(read(&mirror, arc(), (true, SMALL), ends_m).1, 0, "an arc round a boss stays");
    assert!(stays(&run, (false, SMALL), ends), "and on the other hand");
}

// The widest chord sets the bow, not the first one.
#[test]
fn every_chord_of_the_arc_is_read() {
    let (three, ends) = hollow(2, 0.3, 0.003);
    let (r, h) = circle(0.3, 0.003);
    // A third chord twice as long bows four times as far: 0.012 mm.
    let run = vec![three[0], three[1], three[2], on(r, 8.0 * h)];
    assert!(!stays(&run, (true, SMALL), (ends.0, Some(on(r, 10.0 * h)))), "the last chord is past the budget");
    assert!(stays(&three, (true, SMALL), ends), "control: 0.003 mm");
}

// A chord is read by its own side of the area where it has one. A chord
// with the area on the other side than the arc's centre is not read; an
// arc that stands off such a chord stays, for a line would cut deeper
// there than the arc does.
#[test]
fn a_chord_on_the_other_side_keeps_the_arc() {
    let (run, ends) = hollow(3, 0.5, 0.0091);
    let walk = |side: bool, sides: &[Option<bool>]| {
        let mut held = 0;
        proved(&Walk { run: &run, side, sides, rho: SMALL, ends }, arc_over(&run), &mut held, &mut |_, _| {});
        held == 0
    };
    assert!(!walk(true, &[]), "control: the fit's side for each chord");
    assert!(!walk(true, &[None, Some(true), None]), "a chord with no side of its own has the fit's");
    for k in 0..3 {
        let mut sides = [None; 3];
        sides[k] = Some(false);
        assert!(walk(true, &sides), "chord {k} on the other side");
    }
    assert!(walk(false, &[]), "by the fit's side: round a boss");
    assert!(!walk(false, &[Some(true); 3]), "each chord by its own side: a hollow");
}

// A short chord with a turn toward the wall at an end may be a chord of
// a round join. At a 12 mm tool a 0.4 mm chord can stand 0.00333 mm
// inside the offset, so 0.0036 mm of bow stays and 0.0038 mm is held.
// Without the turn the same chord is an edge and both stay.
#[test]
fn a_short_chord_beside_a_turn_toward_the_wall_is_a_join_chord() {
    for (bow, kept) in [(0.0036, true), (0.0038, false)] {
        let (run, ends) = hollow(2, 0.2, bow);
        assert_eq!(stays(&run, (true, LARGE), (turned(&run, 0.05), ends.1)), kept, "bow {bow} beside a join");
        assert!(stays(&run, (true, LARGE), ends), "bow {bow} on edges stays");
    }
}

// A chord whose sagitta on the offset's circle is over 0.006 mm is too
// long to be a join chord: 0.0059 mm is one (0.0012 mm of bow is then
// 0.0071 mm), 0.0061 mm is an edge.
#[test]
fn a_chord_longer_than_a_join_chord_is_an_edge() {
    for (sag, kept) in [(0.0059, false), (0.0061, true)] {
        let half = (LARGE * LARGE - (LARGE - sag) * (LARGE - sag)).sqrt();
        let (run, ends) = hollow(2, half, 0.0012);
        assert_eq!(stays(&run, (true, LARGE), (turned(&run, 0.05), ends.1)), kept, "sagitta {sag} on the offset's circle");
    }
    // The 1 mm chords of a hollow beside a corner of a 3 mm tool's area.
    let (run, ends) = hollow(2, 0.5, 0.0069);
    assert!(stays(&run, (true, SMALL), (turned(&run, 0.05), ends.1)));
}

// An offset radius that is not a number gives no sagitta: the chord is
// read at the bound, 0.006 mm.
#[test]
fn a_radius_that_is_not_a_number_reads_the_join_at_its_bound() {
    for rho in [f64::NAN, 0.0, -1.0] {
        for (bow, kept) in [(0.0009, true), (0.0011, false)] {
            let (run, ends) = hollow(2, 0.2, bow);
            assert_eq!(stays(&run, (true, rho), (turned(&run, 0.05), ends.1)), kept, "radius {rho}, bow {bow}");
        }
    }
}

// An end with no neighbour is read as a turn toward the wall.
#[test]
fn an_unknown_neighbour_is_read_as_a_turn() {
    let (run, ends) = hollow(2, 0.2, 0.0038);
    assert!(stays(&run, (true, LARGE), ends), "0.0038 mm on edges stays");
    assert!(!stays(&run, (true, LARGE), (None, ends.1)), "with no point before it is held");
    assert!(!stays(&run, (true, LARGE), (ends.0, None)), "with no point after it is held");
}

// A turn is read from a sine of one millionth: a turn of 1e-5 toward
// the wall makes its chord a join chord, a turn of 1e-7 does not, and a
// turn toward the area never does.
#[test]
fn a_turn_toward_the_wall_is_read_from_a_millionth() {
    let (run, ends) = hollow(2, 0.2, 0.0038);
    let kept = |t: f64| stays(&run, (true, LARGE), (turned(&run, t), ends.1));
    assert!(!kept(1e-5), "a turn of 1e-5 is a join");
    assert!(kept(1e-7), "a turn of 1e-7 is rounding");
    assert!(kept(-1e-2), "a turn toward the area is no join");
}

// A chord with a vertex past the circle that can be beside a join chord
// (here the walk before the arc is not known) stays a piece of the arc.
// Each chord bows 0.0091 mm: with such a vertex (past by more than the
// lattice, 1e-6 mm) a chord over the budget cannot go back to a line.
#[test]
fn an_arc_stays_where_a_chord_over_the_budget_has_a_vertex_past_its_circle() {
    for (past, kept) in [(0.0, false), (5e-7, false), (2e-6, true), (0.001, true)] {
        let (mut run, ends) = hollow(3, 0.5, 0.0091);
        run[1] = out(run[1], past);
        assert_eq!(stays(&run, (true, SMALL), (None, ends.1)), kept, "a vertex {past} mm past the circle");
    }
}

// A chord that lies past the circle all along: the line is the deeper
// one there, so the arc stays. Here a short chord with both ends past
// the circle, between two chords that bow 0.009 mm. (The bound itself,
// 1e-6 mm, is pinned on exact points in `arc_wall_bow_piece_tests.rs`.)
#[test]
fn an_arc_with_a_chord_past_its_circle_stays() {
    let (r, h) = circle(0.5, 0.0091);
    for (half, past, kept) in [(0.05, 0.0, false), (0.05, 0.0005, true), (0.001, 0.0, false), (0.001, 3e-6, true)] {
        let g = (half / r).asin();
        let run = vec![on(r, 0.0), out(on(r, 2.0 * h), past), out(on(r, 2.0 * h + 2.0 * g), past), on(r, 4.0 * h + 2.0 * g)];
        let ends = (Some(on(r, -2.0 * h)), Some(on(r, 6.0 * h + 2.0 * g)));
        assert_eq!(stays(&run, (true, SMALL), ends), kept, "a {half} mm half chord {past} mm past the circle");
    }
    // And a chord on the other side keeps the arc from a bow of 1e-6 mm.
    for (bow, kept) in [(5e-7, false), (2e-6, true)] {
        let g = ((2.0 * r * bow).sqrt() / r).asin();
        let run = [on(r, -2.0 * g), on(r, 0.0), on(r, 2.0 * h), on(r, 4.0 * h)];
        let (walk, mut held) = (Walk { run: &run, side: true, sides: &[Some(false)], rho: SMALL, ends: (None, None) }, 0);
        proved(&walk, arc_over(&run), &mut held, &mut |_, _| {});
        assert_eq!(held == 0, kept, "an arc {bow} mm off a chord on the other side");
    }
}

// The control reads the larger of an arc's two end radii. An end 0.003 mm
// farther out puts a 0.005 mm bow at 0.008 mm; read at the smaller
// radius it would pass.
#[test]
fn the_larger_end_radius_is_read() {
    let (mut run, ends) = hollow(2, 0.5, 0.005);
    assert!(stays(&run, (true, SMALL), ends), "0.005 mm stays");
    run[2] = out(run[2], 0.003);
    assert!(!stays(&run, (true, SMALL), ends), "0.008 mm at the larger radius is held");
}

// A centre that is not a number gives no bow: the arc is not proved.
#[test]
fn an_arc_with_no_centre_is_held() {
    let (run, ends) = hollow(2, 0.5, 0.002);
    for c in [p(f64::NAN, 0.0), p(0.0, f64::NAN)] {
        for ccw in [true, false] {
            let arc = vec![Seg::Arc { center: c, ccw, to: run[2] }];
            assert_eq!(read(&run, arc, (true, SMALL), ends).0, lines(&run), "{c:?} {ccw}");
        }
    }
}

// The pieces of a fit are walked in order: a line before an arc moves
// the arc's start, and an arc whose end is not a vertex is left alone.
#[test]
fn lines_and_unknown_arcs_pass_through() {
    let (three, ends) = hollow(2, 0.5, 0.0091);
    let mut run = vec![p(5.0, 20.0)];
    run.extend(three);
    let arc = Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[3] };
    assert_eq!(read(&run, vec![Seg::Line(vec![run[1]]), arc], (true, SMALL), ends), (lines(&run), 1));
    let stray = Seg::Arc { center: p(0.0, 0.0), ccw: true, to: p(99.0, 99.0) };
    assert_eq!(read(&run, vec![stray.clone()], (true, SMALL), ends), (vec![stray], 0));
}

// Two arcs of one run: each goes back to its own vertices, once.
#[test]
fn each_arc_of_a_run_is_walked_from_the_end_of_the_one_before() {
    let (run, ends) = hollow(4, 0.5, 0.0091);
    let arc = |k: usize| Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[k] };
    assert_eq!(read(&run, vec![arc(2), arc(4)], (true, SMALL), ends), (lines(&run), 2));
}

// The bounds are fixed numbers: the allowance (0.010) less the solid
// law's chord widening (0.002) and the arc centre's lattice (0.001).
#[test]
fn the_bounds_are_the_stated_numbers() {
    assert_eq!(WALL_BUDGET.to_bits(), 0.007_f64.to_bits());
    assert_eq!(JOIN_SAG_MAX.to_bits(), 0.006_f64.to_bits());
    assert_eq!(VERTEX_PAST.to_bits(), 1e-6_f64.to_bits());
    assert_eq!(RING_BOW_LEAVE.to_bits(), 0.02_f64.to_bits());
}

/// A closed ring of `n` chords on the circle of radius 18 about the
/// origin, counter-clockwise, and the area it bounds.
fn ring(n: usize) -> (Vec<Point2>, Region) {
    let pts: Vec<Point2> = (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|t| p(18.0 * t.cos(), 18.0 * t.sin())).collect();
    let Ok(l) = Loop::new(pts.clone()) else { panic!("loop") };
    let Ok(area) = Region::new(vec![l]) else { panic!("region") };
    let mut pass = pts;
    pass.push(pass[0]);
    (pass, area)
}

fn arcs(segs: &[Seg]) -> usize {
    segs.iter().filter(|s| matches!(s, Seg::Arc { .. })).count()
}

// The ring on a round wall of 99 chords bows 0.00906 mm past each chord:
// no arc at stock to leave 0, every arc again from a leave of 0.02 mm.
#[test]
fn a_coarse_round_ring_walks_its_chords_until_the_leave_holds_the_bow() {
    let (pass, area) = ring(99);
    let fitted = arcs(&ring_fit(&pass, 0.01, &area, (3.0, 0.3), &mut ProofTally::default()));
    for leave in [0.0, 0.019, -0.2, f64::NAN] {
        let mut tally = ProofTally::default();
        let out = ring_fit(&pass, 0.01, &area, (3.0, leave), &mut tally);
        assert_eq!((arcs(&out), out.len()), (0, 99), "leave {leave}: each arc is held");
        // The path's arc note counts each of them as not proved.
        assert_eq!((tally.refused, tally.arcs), (fitted, 0), "leave {leave}");
    }
    for leave in [0.02, 0.3] {
        let mut tally = ProofTally::default();
        let out = ring_fit(&pass, 0.01, &area, (3.0, leave), &mut tally);
        assert_eq!(arcs(&out), out.len(), "leave {leave}: the ring is arcs only");
        assert!(arcs(&out) >= 2, "leave {leave}: {out:?}");
        assert_eq!(tally.refused, 0, "leave {leave}: nothing is held");
    }
}

// 120 chords bow 0.00617 mm: under the budget, so the ring stays arcs
// all round, the pieces at its seam too. The walk runs on past the seam:
// at a 60 mm tool these chords are short enough for join chords, and an
// end read as unknown there would hold the seam's arcs.
#[test]
fn a_finer_round_ring_stays_arcs_across_its_seam() {
    let (pass, area) = ring(120);
    for diameter in [3.0, 60.0] {
        let out = ring_fit(&pass, 0.01, &area, (diameter, 0.0), &mut ProofTally::default());
        assert_eq!(arcs(&out), out.len(), "tool {diameter}: arcs only: {out:?}");
        assert!(arcs(&out) >= 2, "{out:?}");
    }
}

// The radius of a join is the tool radius plus the stock to leave. A
// vertex of the round ring pushed 0.06 mm toward the wall makes the walk
// turn toward the wall at its two neighbours, so the 0.942 mm chords
// beside them may be join chords: their sagitta is 0.00617 mm on a
// circle of radius 18 (an edge: over 0.006) and 0.00584 mm on one of
// radius 19 (a join chord, and with the arc's bow over the budget).
#[test]
fn the_join_radius_is_the_tool_radius_plus_the_leave() {
    let (mut pass, _) = ring(120);
    pass[60] = out(pass[60], 0.06);
    let Ok(l) = Loop::new(pass[..120].to_vec()) else { panic!("loop") };
    let Ok(area) = Region::new(vec![l]) else { panic!("region") };
    let held = |diameter: f64, leave: f64| {
        let mut tally = ProofTally::default();
        ring_fit(&pass, 0.01, &area, (diameter, leave), &mut tally);
        tally.refused
    };
    assert_eq!(held(36.0, 0.0), 0, "radius 18: the chords are edges");
    assert_eq!(held(38.0, 0.0), 2, "radius 19: the arc on each side of the notch is held");
    assert_eq!(held(40.0, -2.0), 0, "radius 20 - 2");
    assert_eq!(held(34.0, 0.019), 0, "radius 17.019");
    assert_eq!(held(38.0, -0.4), 2, "radius 19 - 0.4");
}

// The fit reads the area's side on the first chord of a run that has
// one: here the left, so the arc of the coarse ring is a hollow arc that
// bows 0.00906 mm, and goes back to lines. With the area on the right of
// one later chord (a hole inside the ring there and a patch outside it),
// `ring_fit` hands that chord's own side on: a line would cut deeper
// than the arc there, so the arc stays.
#[test]
fn a_chord_is_read_by_its_own_side_of_the_area() {
    let (ring, _) = ring(99);
    let pass = ring[..=40].to_vec();
    let mut fan = vec![p(0.0, 0.0)];
    fan.extend_from_slice(&pass);
    let mid = p((pass[20].x + pass[21].x) * 0.5, (pass[20].y + pass[21].y) * 0.5);
    // Radially out of and into the ring at the 21st chord.
    let (ux, uy) = (mid.x / mid.x.hypot(mid.y), mid.y / mid.x.hypot(mid.y));
    let square = |from: f64, to: f64| [(from, -0.2), (to, -0.2), (to, 0.2), (from, 0.2)].map(|(d, t)| p(mid.x + ux * d - uy * t, mid.y + uy * d + ux * t)).to_vec();
    let area = |loops: Vec<Vec<Point2>>| {
        let loops: Vec<Loop> = loops.into_iter().map(|l| Loop::new(l).unwrap_or_else(|_| panic!("loop"))).collect();
        Region::new(loops).unwrap_or_else(|_| panic!("region"))
    };
    let (plain, both) = (area(vec![fan.clone()]), area(vec![fan, square(-0.4, -0.01), square(0.01, 0.4)]));
    assert_eq!(super::super::area_left(&both, &pass[..2]), Some(true), "the first chord");
    assert_eq!(super::super::area_left(&both, &pass[20..22]), Some(false), "the 21st");
    let fit = |area: &Region, leave: f64| {
        let mut tally = ProofTally::default();
        let out = ring_fit(&pass, 0.01, area, (3.0, leave), &mut tally);
        (arcs(&out), tally.refused)
    };
    let (fitted, held) = fit(&plain, 0.02);
    assert!(fitted >= 1 && held == 0, "a leave that holds the bow: {fitted} arcs, {held} held");
    assert_eq!(fit(&plain, 0.0), (0, fitted), "control: each arc is walked");
    assert_eq!(fit(&both, 0.02), (fitted, 0), "the same fit with the hole and the patch");
    assert_eq!(fit(&both, 0.0), (1, fitted - 1), "the arc over the 21st chord stays");
}
