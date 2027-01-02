//! Pins of `ring_arc_main::or_main` (#9276): which of the two paths is
//! posted. The path with lines is, where each of its moves is the move of
//! `main`, but for arcs of `main` cut as lines of their own vertices.

use std::cell::Cell;

use super::*;
use crate::cl::MoveKind::{Feed, Plunge, Rapid};
use crate::cl::{Cycle, CycleKind};

#[path = "ring_arc_main_path_tests.rs"]
mod path;
#[path = "ring_arc_main_set_tests.rs"]
mod set;
#[path = "ring_arc_twin_tests.rs"]
mod twin;

type Xy = (f64, f64);

/// The arc of these pins: about (0, 0) with radius 10, counter-clockwise
/// from V0 to V3 over the vertices V1 and V2, all four on whole numbers.
const V: [Xy; 4] = [(10.0, 0.0), (8.0, 6.0), (6.0, 8.0), (0.0, 10.0)];
/// Two points of its circle, where corner arcs cut it short: one between
/// V0 and V1, and one between V2 and V3.
const CUT: [Xy; 2] = [(9.6, 2.8), (2.8, 9.6)];

fn at(p: Xy) -> Point3 {
    Point3::new(p.0, p.1, -1.0)
}

/// A feed line to `to`.
fn l(to: Xy) -> Move {
    Move::new(Feed, at(to), at(to), Some(600.0))
}

/// A feed on the arc of these pins to `to`.
fn a(to: Xy) -> Move {
    l(to).with_arc(Point2::new(0.0, 0.0), true)
}

/// The path of `moves`, each one from where the last one ended.
fn path(moves: &[Move]) -> Toolpath {
    let mut from = at((12.0, -3.0));
    Toolpath::new(moves.iter().map(|m| Move { from: std::mem::replace(&mut from, m.to), ..*m }).collect())
}

/// Whether [`or_main`] posts `ours`, whose fit put a line in the place of
/// a part of an arc for each of `back`, and not `main`. Each path is made
/// once.
fn posts_lines(ours: &Toolpath, main: &Toolpath, back: &[(Xy, Xy)]) -> bool {
    let runs = Cell::new((0, 0));
    let posted = or_main(|| {
        let (o, m) = runs.get();
        if main_fit() {
            runs.set((o, m + 1));
            return Ok(main.clone());
        }
        runs.set((o + 1, m));
        back.iter().for_each(|(p, q)| line_for_arc(Point2::new(p.0, p.1), Point2::new(q.0, q.1), Point2::new(0.0, 0.0), true));
        Ok(ours.clone())
    });
    assert_eq!(runs.get(), (1, usize::from(!back.is_empty())));
    let Ok(posted) = posted else { panic!("no path") };
    assert!(posted == *ours || posted == *main);
    posted == *ours
}

/// The chords of the arc of these pins.
const CHORDS: [(Xy, Xy); 3] = [(V[0], V[1]), (V[1], V[2]), (V[2], V[3])];

/// A line to V0, `arc` in the place of the arc, and a line from V3.
fn round(arc: &[Move]) -> Toolpath {
    path(&[&[l(V[0])], arc, &[l((-5.0, 10.0))]].concat())
}

// No line was put in the place of an arc: the emitter runs once and its
// path is posted.
#[test]
fn a_path_with_no_arc_put_back_is_made_once() {
    assert!(posts_lines(&round(&[a(V[3])]), &round(&[a(V[1])]), &[]));
}

// The arc goes back to lines, as a whole or round a piece of it that
// stays, at its start, in the middle or at its end.
#[test]
fn a_path_that_is_main_but_for_lines_in_the_place_of_an_arc_is_posted() {
    let main = round(&[a(V[3])]);
    for ours in [
        vec![l(V[1]), l(V[2]), l(V[3])],
        vec![a(V[1]), l(V[2]), l(V[3])],
        vec![l(V[1]), a(V[2]), l(V[3])],
        vec![l(V[1]), l(V[2]), a(V[3])],
        vec![a(V[1]), l(V[2]), a(V[3])],
    ] {
        assert!(posts_lines(&round(&ours), &main, &CHORDS), "{ours:?}");
    }
    // The same arc on two levels, and clockwise.
    let two = |arc: &[Move]| path(&[&[l(V[0])], arc, &[l((12.0, 0.0)), l(V[0])], arc].concat());
    assert!(posts_lines(&two(&[l(V[1]), l(V[2]), l(V[3])]), &two(&[a(V[3])]), &CHORDS));
    let back = |to| l(to).with_arc(Point2::new(0.0, 0.0), false);
    let (ours, main) = (path(&[l(V[3]), l(V[2]), back(V[0])]), path(&[l(V[3]), back(V[0])]));
    let posted = or_main(|| {
        line_for_arc(Point2::new(0.0, 10.0), Point2::new(6.0, 8.0), Point2::new(0.0, 0.0), false);
        Ok(if main_fit() { main.clone() } else { ours.clone() })
    });
    assert!(posted.is_ok_and(|t| t == ours));
}

// A corner arc cut the arc of `main` short, on one side or on both. The
// pieces of the arc that stay there end where the arc of `main` does, and
// the lines are inside the span that is left. (No line can start there.)
#[test]
fn lines_inside_the_span_that_the_corners_left_are_posted() {
    let cut = |arc: &[Move]| path(&[&[l(CUT[0])], arc, &[l((3.0, 20.0))]].concat());
    assert!(posts_lines(&cut(&[a(V[1]), l(V[2]), a(CUT[1])]), &cut(&[a(CUT[1])]), &CHORDS));
    assert!(posts_lines(&cut(&[a(V[1]), l(V[2]), l(V[3])]), &cut(&[a(V[3])]), &CHORDS));
    // Lines that are no chord of the vertices, to the cut and from it.
    assert!(!posts_lines(&cut(&[l(V[1]), l(V[2]), l(V[3])]), &cut(&[a(V[3])]), &CHORDS), "from the cut");
    assert!(!posts_lines(&round(&[l(V[1]), l(V[2]), l(CUT[1])]), &round(&[a(CUT[1])]), &CHORDS), "to the cut");
    // The lines run on to the vertex where the arc of main ends before it.
    assert!(!posts_lines(&round(&[l(V[1]), l(V[2]), l(V[3])]), &round(&[a(CUT[1])]), &CHORDS), "past the end");
    // They start at the vertex where the arc of main starts after it.
    let late = |arc: &[Move]| path(&[&[l(V[0])], arc].concat());
    assert!(!posts_lines(&late(&[l(V[1]), l(V[2]), l(V[3])]), &late(&[l(CUT[0]), a(V[3])]), &CHORDS), "before the start");
}

// The cases that made this rule: an arc went back to lines, and the
// corner arc or the arc after it is another one than on `main`. Here the
// ring runs on from V3 to a corner arc (about (-5, 9), radius 1) and to
// an arc about (-6, 0).
#[test]
fn another_corner_arc_or_a_longer_neighbour_is_the_path_of_main() {
    let corner = |from: f64, r: f64, to: Xy| [l((from, 10.0)), l(to).with_arc(Point2::new(from, 10.0 - r), true)];
    let next = |to: Xy| l(to).with_arc(Point2::new(-6.0, 0.0), true);
    let lines = [l(V[0]), l(V[1]), l(V[2]), l(V[3])];
    let ring = |arc: &[Move], turn: [Move; 2], rest: &[Move]| path(&[arc, &turn, rest].concat());
    let (big, small) = (corner(-5.0, 1.0, (-6.0, 9.0)), corner(-5.5, 0.5, (-6.0, 9.5)));
    let main = ring(&[l(V[0]), a(V[3])], big, &[next((-15.0, 0.0))]);
    assert!(posts_lines(&ring(&lines, big, &[next((-15.0, 0.0))]), &main, &CHORDS), "control: the same corner");
    assert!(!posts_lines(&ring(&lines, small, &[next((-15.0, 0.0))]), &main, &CHORDS), "a smaller corner arc, and the next arc starts farther out");
    let radius = [big[0], l((-6.0, 9.0)).with_arc(Point2::new(-5.0, 9.000001), true)];
    assert!(!posts_lines(&ring(&lines, radius, &[next((-15.0, 0.0))]), &main, &CHORDS), "a corner arc of another radius between the same ends");
    let end = [big[0], l((-6.0, 9.000001)).with_arc(Point2::new(-5.0, 9.0), true)];
    assert!(!posts_lines(&ring(&lines, end, &[next((-15.0, 0.0))]), &main, &CHORDS), "a corner arc that ends one lattice step off");
    assert!(!posts_lines(&ring(&lines, big, &[next((-14.9, 1.3))]), &main, &CHORDS), "the next arc ends elsewhere");
    let sharp = [l((-5.0, 10.0)), l((-6.0, 9.0))];
    assert!(!posts_lines(&ring(&lines, sharp, &[next((-15.0, 0.0))]), &main, &CHORDS), "a corner that stays sharp");
}

// What the crossing law can do after the fit: it gives an arc up in one
// of the two paths only. In both, the same way, is no difference.
#[test]
fn an_arc_given_up_in_one_path_only_is_the_path_of_main() {
    let (next, chord) = (l((-10.0, 0.0)).with_arc(Point2::new(0.0, 0.0), true), l((-10.0, 0.0)));
    let ring = |arc: &[Move], rest: Move| path(&[&[l(V[0])], arc, &[rest]].concat());
    let lines = [l(V[1]), l(V[2]), l(V[3])];
    assert!(posts_lines(&ring(&lines, next), &ring(&[a(V[3])], next), &CHORDS), "control: the next arc stays in both");
    assert!(posts_lines(&ring(&lines, chord), &ring(&[a(V[3])], chord), &CHORDS), "given up in both");
    assert!(!posts_lines(&ring(&lines, next), &ring(&[a(V[3])], chord), &CHORDS), "main gave it up");
    assert!(!posts_lines(&ring(&lines, chord), &ring(&[a(V[3])], next), &CHORDS), "main keeps it");
    // The piece of the arc is given up too: its chord is no line of the fit.
    assert!(!posts_lines(&ring(&lines, next), &ring(&[a(V[3])], next), &[CHORDS[0], CHORDS[2]]), "the piece between two lines");
}

// Each line is one that the fit put in the place of this arc, on its
// level and at its feed, one after the other along the arc.
#[test]
fn a_move_that_is_no_line_for_the_arc_is_the_path_of_main() {
    let main = round(&[a(V[3])]);
    let lines = [l(V[1]), l(V[2]), l(V[3])];
    assert!(posts_lines(&round(&lines), &main, &CHORDS), "control");
    let with = |k: usize, m: Move| {
        let mut moves = lines;
        moves[k] = m;
        round(&moves)
    };
    for k in 0..3 {
        let m = lines[k];
        for (what, other) in [
            ("a plunge", Move { kind: Plunge, ..m }),
            ("a rapid", Move { kind: Rapid, feed: None, ..m }),
            ("another feed", Move { feed: Some(601.0), ..m }),
            ("a leaning tool", Move { axis: Some([0.0, 0.6, 0.8]), ..m }),
            ("a turning part", Move { rotary: Some(1.0), ..m }),
            ("another level", Move { to: Point3::new(m.to.x, m.to.y, -1.000001), ..m }),
            ("another centre", m.with_arc(Point2::new(0.0, 0.000001), true)),
            ("the other hand", m.with_arc(Point2::new(0.0, 0.0), false)),
        ] {
            assert!(!posts_lines(&with(k, other), &main, &CHORDS), "{what} at line {k}");
        }
        let but_one: Vec<_> = CHORDS.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, c)| *c).collect();
        assert!(!posts_lines(&round(&lines), &main, &but_one), "line {k} is not one of the fit");
    }
    assert!(!posts_lines(&round(&[l(V[1]), l(V[3])]), &main, &CHORDS), "a vertex is left out");
    assert!(!posts_lines(&round(&[a(V[1]), a(V[2]), l(V[3])]), &main, &CHORDS), "an arc cut in two");
    let zigzag = [(V[0], V[2]), (V[2], V[1]), (V[1], V[3])];
    assert!(!posts_lines(&round(&[l(V[2]), l(V[1]), l(V[3])]), &main, &zigzag), "back along the arc");
    assert!(!posts_lines(&round(&[l(V[1]), l(V[2])]), &main, &CHORDS), "the lines stop before the end");
    for k in 1..=3 {
        let mut gap = round(&lines);
        gap.moves[k].from.y += 1e-6;
        assert!(!posts_lines(&gap, &main, &CHORDS), "line {k} does not start where the last move ended");
    }
    // The line belongs to an arc about another centre, or of the other hand.
    for (c, ccw) in [((0.000001, 0.0), true), ((0.0, 0.0), false)] {
        let posted = or_main(|| {
            CHORDS.iter().for_each(|(p, q)| line_for_arc(Point2::new(p.0, p.1), Point2::new(q.0, q.1), Point2::new(c.0, c.1), ccw));
            Ok(if main_fit() { main.clone() } else { round(&lines) })
        });
        assert!(posted.is_ok_and(|t| t == main), "centre {c:?}, ccw {ccw}");
    }
}

// A line to a point past the circle of the arc is deeper than the arc
// beside that point. Up to one lattice step it is on the circle.
#[test]
fn a_line_to_a_point_past_the_circle_is_the_path_of_main() {
    for (past, stays) in [(0.0, true), (0.9e-6, true), (1.1e-6, false), (1e-3, false), (-1e-3, true)] {
        let v = (8.0 * (1.0 + 0.1 * past), 6.0 * (1.0 + 0.1 * past));
        let chords = [(V[0], v), (v, V[3])];
        assert_eq!(posts_lines(&round(&[l(v), l(V[3])]), &round(&[a(V[3])]), &chords), stays, "{past} mm past the circle");
    }
    // The circle runs through the end of the arc that is farther out: the
    // two ends of a rounded arc can be more than one lattice step apart.
    let (out, chords) = ((0.0, 10.000002), [CHORDS[0], CHORDS[1], (V[2], (0.0, 10.000002))]);
    assert!(posts_lines(&path(&[l(V[0]), l(V[1]), l(V[2]), l(out)]), &path(&[l(V[0]), a(out)]), &chords), "the farther end");
}

// Every other move is the one of `main`, in the same place; none is
// added and none is missing. And what is said of the path but its moves
// is the same, except the notes: they count the arcs of their own path.
#[test]
fn any_other_difference_is_the_path_of_main() {
    let main = round(&[a(V[3])]);
    let ours = round(&[l(V[1]), l(V[2]), l(V[3])]);
    let mut more = ours.clone();
    more.moves.push(Move::new(Rapid, at((-5.0, 10.0)), Point3::new(-5.0, 10.0, 5.0), None));
    assert!(!posts_lines(&more, &main, &CHORDS), "a move more at the end");
    let mut fewer = ours.clone();
    fewer.moves.pop();
    assert!(!posts_lines(&fewer, &main, &CHORDS), "the last move is missing");
    assert!(!posts_lines(&path(&[l(V[1]), l(V[2]), l(V[3]), l((-5.0, 10.0))]), &main, &CHORDS), "the first move is missing");
    let mut link = ours.clone();
    link.moves[0] = Move { kind: Rapid, feed: None, ..link.moves[0] };
    assert!(!posts_lines(&link, &main, &CHORDS), "a link of another kind");
    // Over to `p` and down there, up again, and on to one point: the moves
    // after the three are equal, and so are all the feeds.
    let dive = |arc: &[Move], p: Xy, z: f64| {
        let to = |kind, p: Xy, z| Move::new(kind, at(p), Point3::new(p.0, p.1, z), None);
        path(&[&[l(V[0])], arc, &[to(Rapid, p, 5.0), to(Plunge, p, z), to(Rapid, (0.0, 0.0), 5.0)]].concat())
    };
    let (lines, arc) = ([l(V[1]), l(V[2]), l(V[3])], [a(V[3])]);
    assert!(posts_lines(&dive(&lines, (3.0, 3.0), -1.0), &dive(&arc, (3.0, 3.0), -1.0), &CHORDS), "control: the same plunge");
    assert!(!posts_lines(&dive(&lines, (3.0, 3.000001), -1.0), &dive(&arc, (3.0, 3.0), -1.0), &CHORDS), "a rapid and a plunge at another place");
    assert!(!posts_lines(&dive(&lines, (3.0, 3.0), -1.000001), &dive(&arc, (3.0, 3.0), -1.0), &CHORDS), "a deeper plunge");
    let noted = |t: &Toolpath, n: &str| Toolpath { notes: vec![n.into()], ..t.clone() };
    assert!(posts_lines(&noted(&ours, "arc output: of 9 fitted arcs, 1 could not be proved"), &main, &CHORDS), "the count of the fit");
    assert!(!posts_lines(&noted(&ours, "1 of 9 corners kept sharp"), &noted(&main, "1 of 8 corners kept sharp"), &CHORDS), "another note");
    assert!(!posts_lines(&ours, &noted(&main, "a note"), &CHORDS), "a note less");
    let hole = Cycle { kind: CycleKind::Drill, xy: Point2::new(0.0, 0.0), entry_z: 0.0, r_z: 1.0, bottom_z: -1.0, peck: 0.0, dwell: 0.0, first_move: 0, deep: None };
    for other in [Toolpath { cycles: vec![hole], ..ours.clone() }, Toolpath { skipped: 1, ..ours.clone() }, Toolpath { lost: vec!["lost".into()], ..ours }] {
        assert!(!posts_lines(&other, &main, &CHORDS));
    }
}

// Where one of the two runs gives no path, the answer is the one of
// `main`; with no arc put back it is the only run's.
#[test]
fn an_error_is_the_answer_of_main() {
    let main = round(&[a(V[3])]);
    let run = |held: bool, ours: bool, mains: bool| {
        or_main(|| {
            if held {
                line_for_arc(Point2::new(10.0, 0.0), Point2::new(8.0, 6.0), Point2::new(0.0, 0.0), true);
            }
            if if main_fit() { mains } else { ours } { Ok(main.clone()) } else { Err(GenError::Invalid(if main_fit() { "main" } else { "ours" }.into())) }
        })
    };
    let said = |r: Result<Toolpath, GenError>| r.err().map(|e| e.to_string());
    assert_eq!(said(run(true, false, true)), None);
    assert!(said(run(true, true, false)).is_some_and(|e| e.contains("main")));
    assert!(said(run(true, false, false)).is_some_and(|e| e.contains("main")));
    assert!(said(run(false, false, true)).is_some_and(|e| e.contains("ours")));
    let runs = Cell::new(0);
    let stopped = or_main(|| {
        runs.set(runs.get() + 1);
        line_for_arc(Point2::new(10.0, 0.0), Point2::new(8.0, 6.0), Point2::new(0.0, 0.0), true);
        if main_fit() { Ok(main.clone()) } else { Err(GenError::Cancelled) }
    });
    assert_eq!((stopped, runs.get()), (Err(GenError::Cancelled), 1), "a cancelled run stays cancelled");
}

// A call inside a call belongs to the outer one: the inner emitter runs
// once for each run of the outer one, and the outer one decides.
#[test]
fn a_call_inside_a_call_is_the_outer_ones() {
    let (ours, main, inner_runs) = (round(&[a(V[1]), l(V[2]), l(V[3])]), round(&[a(V[3])]), Cell::new(0));
    let posted = or_main(|| {
        let inner = or_main(|| {
            inner_runs.set(inner_runs.get() + 1);
            line_for_arc(Point2::new(8.0, 6.0), Point2::new(6.0, 8.0), Point2::new(0.0, 0.0), true);
            Ok(if main_fit() { main.clone() } else { ours.clone() })
        });
        assert!(inner.as_ref().is_ok_and(|t| *t == if main_fit() { main.clone() } else { ours.clone() }), "the inner call runs the fit that the outer one asks for");
        inner
    });
    assert!(posted.is_ok_and(|t| t == main), "one of its two lines is not known: the outer call posts the path of main");
    assert_eq!(inner_runs.get(), 2);
}

// After a run nothing is left: the next path starts with the fit of this
// change and with no line, also where the emitter panicked in the run
// with the fit of `main`. A line from outside a run is kept by nobody.
#[test]
fn a_run_leaves_nothing_behind() {
    let clean = || RUN.with_borrow(|r| !r.on && !r.main && r.lines.is_empty());
    assert!(posts_lines(&round(&[l(V[1]), l(V[2]), l(V[3])]), &round(&[a(V[3])]), &CHORDS));
    assert!(clean());
    let caught = std::panic::catch_unwind(|| {
        or_main(|| {
            line_for_arc(Point2::new(0.0, 0.0), Point2::new(1.0, 0.0), Point2::new(0.0, 0.0), true);
            assert!(!main_fit(), "the emitter fails in the second run");
            Ok(Toolpath::default())
        })
    });
    assert!(caught.is_err());
    assert!(clean(), "the fit of main is not left on");
    line_for_arc(Point2::new(0.0, 0.0), Point2::new(1.0, 0.0), Point2::new(0.0, 0.0), true);
    assert!(clean(), "a fit that is called by itself (a unit test) starts no run");
}
