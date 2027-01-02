//! Pins of how a vertex past the circle of a #9241 ring arc is read, and
//! of the turn of a mirrored walk.

use super::super::*;
use super::{hollow, on, p, turned};
#[path = "arc_wall_bow_blend_tests.rs"]
mod blend;
#[path = "arc_wall_bow_piece_tests.rs"]
mod piece;

// The bow is read at the larger of the arc's two end radii, and a vertex
// past the circle from the smaller one.
//
// The arc here ends 0.004 mm outside the circle of its start (radius
// 13.74). Its first chord has a sagitta of 0.0035 mm, so it bows
// 0.0075 mm at the larger radius, over the budget; at the smaller it
// would pass. Its third vertex is raised: by 0.007 mm it is under the
// bow and the arc goes back (the first chord to a line), by 0.008 mm it
// is over and the arc stays. Read from the larger radius, 0.008 mm would
// be 0.004 mm. The chords are edges at the 1 mm tool of the test.
#[test]
fn the_bow_is_read_at_the_larger_end_radius_and_a_vertex_from_the_smaller() {
    let r = 13.74_f64;
    let turn = |half: f64| 2.0 * (half / r).asin();
    let (h, k) = (turn((2.0 * r * 0.0035).sqrt()), turn(0.1));
    for (raised, kept) in [(0.007, false), (0.008, true)] {
        let run = [on(r, 0.0), on(r, h), on(r + raised, h + k), on(r, h + 2.0 * k), on(r + 0.004, h + 3.0 * k)];
        let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[4] }];
        let mut held = 0;
        proved(&Walk { run: &run, side: true, sides: &[], rho: 0.5, ends: (None, None) }, arc, &mut held, &mut |_, _| {});
        assert_eq!(held == 0, kept, "the third vertex {raised} mm past the circle of the start");
    }
}

// The largest bow of the chords over the budget is what a vertex past the
// circle is held against, not the last one. The first chord here bows
// 0.012 mm, the last 0.008 mm, and a vertex between them stands past the
// circle: by 0.010 mm the arc goes back to lines, by 0.013 mm it stays.
#[test]
fn the_largest_bow_over_the_budget_is_held_against_the_vertices() {
    let r = 13.74_f64;
    let turn = |half: f64| 2.0 * (half / r).asin();
    let (a, k, b) = (turn((2.0 * r * 0.012).sqrt()), turn(0.1), turn((2.0 * r * 0.008).sqrt()));
    for (raised, kept) in [(0.010, false), (0.013, true)] {
        let run = [on(r, 0.0), on(r, a), on(r + raised, a + k), on(r, a + 2.0 * k), on(r, a + 2.0 * k + b)];
        let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[4] }];
        let mut held = 0;
        proved(&Walk { run: &run, side: true, sides: &[], rho: 1.5, ends: (None, None) }, arc, &mut held, &mut |_, _| {});
        assert_eq!(held == 0, kept, "a vertex {raised} mm past the circle");
    }
}

// With the area on the right a turn toward the wall is a left turn. The
// mirror of a walk that turns toward the area all the way has no join
// chord (0.0038 mm of bow stays); the mirror of one that turns toward
// the wall before its first chord has one (0.0038 + 0.0033 mm is held).
#[test]
fn a_turn_toward_the_wall_is_read_on_either_hand() {
    let (run, ends) = hollow(2, 0.2, 0.0038);
    let flip = |q: Point2| p(-q.x, q.y);
    let mirror: Vec<Point2> = run.iter().map(|q| flip(*q)).collect();
    let held = |before: Option<Point2>| {
        let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: false, to: mirror[2] }];
        let mut held = 0;
        proved(&Walk { run: &mirror, side: false, sides: &[], rho: 6.0, ends: (before.map(flip), ends.1.map(flip)) }, arc, &mut held, &mut |_, _| {});
        held
    };
    assert_eq!(held(ends.0), 0, "every turn toward the area: the chords are edges");
    assert_eq!(held(turned(&run, 0.05)), 1, "a turn toward the wall before the first chord");
}

// The smaller end radius can be the arc's last one. The walk of the first
// test backwards (clockwise, the area on the right): the arc starts
// 0.004 mm outside the circle of its end, and the raised vertex reads as
// before, 0.007 mm (back to lines) and 0.008 mm (stays).
#[test]
fn the_smaller_end_radius_is_read_where_it_is_the_last() {
    let r = 13.74_f64;
    let turn = |half: f64| 2.0 * (half / r).asin();
    let (h, k) = (turn((2.0 * r * 0.0035).sqrt()), turn(0.1));
    for (raised, kept) in [(0.007, false), (0.008, true)] {
        let run = [on(r + 0.004, h + 3.0 * k), on(r, h + 2.0 * k), on(r + raised, h + k), on(r, h), on(r, 0.0)];
        let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: false, to: run[4] }];
        let mut held = 0;
        proved(&Walk { run: &run, side: false, sides: &[], rho: 0.5, ends: (None, None) }, arc, &mut held, &mut |_, _| {});
        assert_eq!(held == 0, kept, "the third vertex {raised} mm past the circle of the end");
    }
}

// A vertex between two chords that are not read is not read either. The
// first chord here bows 0.008 mm and is read; the two after it have the
// area on the other side, and the vertex between them stands 0.02 mm
// past the circle, away from the wall. The arc goes back to lines: its
// lines are no deeper than it at any chord that is read.
#[test]
fn a_vertex_between_two_chords_that_are_not_read_does_not_keep_the_arc() {
    let r = 13.74_f64;
    let turn = |half: f64| 2.0 * (half / r).asin();
    let (a, k) = (turn((2.0 * r * 0.008).sqrt()), turn(0.1));
    let run = [on(r, 0.0), on(r, a), on(r + 0.02, a + k), on(r, a + 2.0 * k)];
    let arc = || vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[3] }];
    let mut held = 0;
    proved(&Walk { run: &run, side: true, sides: &[None, Some(false), Some(false)], rho: 1.5, ends: (None, None) }, arc(), &mut held, &mut |_, _| {});
    assert_eq!(held, 1, "the vertex of the two unread chords is not held against the bow");
    // Control: the same vertex at the end of a chord that is read keeps the arc.
    let mut held = 0;
    proved(&Walk { run: &run, side: true, sides: &[None, None, Some(false)], rho: 1.5, ends: (None, None) }, arc(), &mut held, &mut |_, _| {});
    assert_eq!(held, 0, "read, it stands farther past the circle than the arc bows");
}

// An arc is looked for past the vertex it starts on: a ring that closes
// on its first vertex is walked all round, not read as an arc of no
// chords. 99 chords of 1.142 mm on a radius of 18 bow 0.00906 mm.
#[test]
fn an_arc_that_ends_on_its_first_vertex_is_read_all_round() {
    let step = std::f64::consts::TAU / 99.0;
    let mut run: Vec<Point2> = (0..99).map(|k| on(18.0, step * f64::from(k))).collect();
    run.push(run[0]);
    let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[0] }];
    let mut held = 0;
    let out = proved(&Walk { run: &run, side: true, sides: &[], rho: 1.5, ends: (None, None) }, arc, &mut held, &mut |_, _| {});
    assert_eq!((held, out.len()), (1, 99), "the ring goes back to its 99 lines");
}
