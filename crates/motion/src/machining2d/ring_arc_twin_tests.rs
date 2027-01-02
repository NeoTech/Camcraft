//! Pins of `ring_arc_twin` (#9276): a step after the emitter gives what
//! it gives on the path of `main`, wherever the lines in the place of a
//! ring arc change more than those lines.
//! Provenance: our own fixtures; the pocket with the start point is from
//! our own check of this change.

use super::super::super::ring_arc_twin::{main_of, then, watched, with_main};
use super::super::{line_for_arc, main_fit, or_main};
use crate::cl::MoveKind::{Feed, Rapid};
use crate::cl::{Move, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::pass_start::{PassStart, StartSide};
use crate::machining2d::pocket::{PocketParams, PocketStrategy};
use crate::machining2d::{CornerRelief, GenError, OFFSET_PICK_Z_UNREAD, adaptive_spiral_avoid, notes_but_fit, offset_picked_on};
use crate::machining3d::LevelSeam;
use crate::verify::{AvoidItem, AvoidSpec, Cutter};

const O: Point2 = Point2 { x: 0.0, y: 0.0 };

fn at(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A rapid, and an arc about (0, 0) with radius 10 from (10, 0) to
/// (0, 10); or in its place the two lines over its vertex (6, 8).
fn round(lines: bool) -> Toolpath {
    let (from, vertex, to) = (at(10.0, 0.0, -1.0), at(6.0, 8.0, -1.0), at(0.0, 10.0, -1.0));
    let mut moves = vec![Move::new(Rapid, at(10.0, 0.0, 5.0), from, None)];
    if lines {
        moves.extend([Move::new(Feed, from, vertex, Some(600.0)), Move::new(Feed, vertex, to, Some(600.0))]);
    } else {
        moves.push(Move::new(Feed, from, to, Some(600.0)).with_arc(O, true));
    }
    let mut path = Toolpath::new(moves);
    path.notes = vec!["arc output: of 1 fitted arcs, 1 could not be proved".into(), "a note".into()];
    if !lines {
        path.notes.remove(0);
    }
    path
}

/// [`round`], `z` lower.
fn lower(lines: bool, z: f64) -> Toolpath {
    let mut path = round(lines);
    for m in &mut path.moves {
        (m.from.z, m.to.z) = (m.from.z - z, m.to.z - z);
    }
    path
}

/// [`lower`] as the emitter gives it out.
fn made_at(z: f64) -> Result<Toolpath, GenError> {
    or_main(|| {
        line_for_arc(Point2::new(10.0, 0.0), Point2::new(6.0, 8.0), O, true);
        line_for_arc(Point2::new(6.0, 8.0), Point2::new(0.0, 10.0), O, true);
        Ok(lower(!main_fit(), z))
    })
}

fn made() -> Result<Toolpath, GenError> {
    made_at(0.0)
}

fn no(why: &str) -> Result<Toolpath, GenError> {
    Err(GenError::Invalid(why.into()))
}

fn has_arc(t: &Toolpath) -> bool {
    t.moves.iter().any(|m| m.arc.is_some())
}

// The step does the same to both paths: the path with the lines stays,
// with what the step did, and so does the path of main beside it.
#[test]
fn a_step_that_reads_lines_and_arcs_alike_keeps_the_lines() {
    let step = |mut t: Toolpath| {
        t.moves[0].from.z = 9.0;
        t.notes.push("said after it".into());
        Ok(t)
    };
    let (after, watched) = watched(|| {
        let after = then(made, step).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(*main_of(&after), step(round(false)).unwrap_or_else(|e| panic!("{e}")), "beside it, with the step done");
        // Notes said later do not hide it.
        let later = Toolpath { notes: Vec::new(), ..after.clone() };
        assert!(has_arc(&main_of(&later)));
        after
    });
    assert_eq!(after, step(round(true)).unwrap_or_else(|e| panic!("{e}")));
    assert!(watched);
}

// The step tells a line from an arc: it refuses the lines, says another
// note, or changes another move. The answer is the one of main, a refusal
// too, and also where only main is refused.
#[test]
fn a_step_that_tells_a_line_from_an_arc_gives_what_it_gives_on_main() {
    let on_lines = |t: &Toolpath| !has_arc(t);
    let said = |mut t: Toolpath, n: &str| {
        t.notes.push(n.into());
        Ok(t)
    };
    let lifted = |mut t: Toolpath, z: f64| {
        t.moves[0].from.z = z;
        Ok(t)
    };
    type Step<'a> = &'a dyn Fn(Toolpath) -> Result<Toolpath, GenError>;
    let steps: [(&str, Step); 5] = [
        ("refused", &|t| if on_lines(&t) { no("no arc") } else { Ok(t) }),
        ("another note", &|t| { let n = if on_lines(&t) { "one" } else { "two" }; said(t, n) }),
        ("a note more", &|t| if on_lines(&t) { said(t, "more") } else { Ok(t) }),
        ("another move", &|t| { let z = if on_lines(&t) { 7.0 } else { 8.0 }; lifted(t, z) }),
        ("main refused", &|t| if on_lines(&t) { Ok(t) } else { no("an arc") }),
    ];
    for (what, step) in steps {
        let (got, watched) = watched(|| then(made, step));
        assert_eq!(got, step(round(false)), "{what}");
        assert!(!watched, "{what}: no path with lines was given out");
    }
    assert_eq!(then(made, |t| no(if on_lines(&t) { "lines" } else { "arcs" })), no("arcs"), "both refused: the words of main");
}

// The paths are kept for the calls that ask for them, and no longer.
#[test]
fn the_path_of_main_is_kept_while_somebody_asks_for_it() {
    let lines = made().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(*main_of(&lines), lines, "nobody asked");
    let (two, found) = watched(|| {
        let first = made();
        // A second path of the job does not hide the first one.
        let (_, inner) = watched(|| or_main(|| Ok(Toolpath::new(vec![Move::new(Rapid, at(0.0, 0.0, 1.0), at(1.0, 0.0, 1.0), None)]))));
        assert!(inner && main_of(&lines).moves == round(false).moves);
        // Nor does one with lines: each path has its own beside it.
        let second = made_at(1.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((&*main_of(&lines), &*main_of(&second)), (&round(false), &lower(false, 1.0)));
        assert_eq!(*main_of(&lower(true, 2.0)), lower(true, 2.0), "a path that was not given out");
        first
    });
    assert!(found && two == Ok(lines.clone()));
    assert_eq!(*main_of(&lines), lines, "forgotten after it");
    assert!(!watched(|| or_main(|| Ok(round(false)))).1, "no lines");
    let stopped = std::panic::catch_unwind(|| watched(|| made().map(|_| panic!("in the job"))));
    assert!(stopped.is_err() && *main_of(&lines) == lines, "forgotten after a panic");
}

// Under `with_main` each path is the one of main, also in a call inside
// it, and none after it.
#[test]
fn with_main_makes_the_arcs_of_main() {
    let (arcs, lines) = watched(|| with_main(|| [made(), then(made, Ok), watched(made).0]));
    assert!(!lines && arcs.iter().all(|t| *t == Ok(round(false))), "{arcs:?}");
    let outer = with_main(|| or_main(|| made().map(|_| round(!main_fit()))));
    assert_eq!(outer, Ok(round(false)), "after an emitter inside the emitter");
    assert_eq!(made(), Ok(round(true)), "after it");
    assert!(watched(|| { _ = with_main(made); made() }).1, "after it in the same job");
}

fn params(strategy: PocketStrategy) -> PocketParams {
    PocketParams {
        tool_diameter: 1.0,
        stepover: 0.4,
        stock_to_leave: 0.005,
        clearance_z: 10.0,
        top_z: 2.0,
        bottom_z: 0.0,
        stepdown: 2.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        retract_z: Some(4.0),
        entry: Entry3D::Helix,
        helix_radius: 0.5,
        optimal_load: 0.25,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
    }
}

// The job that our own check found: a 2D Offset from Outside with a Helix
// entry and a start point. The reader of the start point took the first arc of
// the ring for the arc of an Arc entry, and with lines there it gave another
// answer than on main. Since #3325 that reader is in the emitter and reads the
// record of the entry. For start points all round the pocket the answer is the
// one of main: the same refusal, or the same path but for the lines.
#[test]
fn a_start_point_gets_the_answer_of_main() {
    let wall = (0..48).map(|k| std::f64::consts::TAU * f64::from(k) / 48.0).map(|t| Point2::new(7.0 * t.cos(), 5.6 * t.sin())).collect();
    let area = Loop::new(wall).and_then(|l| Region::new(vec![l])).unwrap_or_else(|e| panic!("{e}"));
    let p = PocketParams { tool_diameter: 3.0, stepover: 1.2, helix_radius: 1.2, ..params(PocketStrategy::Waterline) };
    let side = StartSide::from(PassStart::Outside);
    let (mut refused, mut held, mut lines) = (0, 0, 0);
    for k in 0..72 {
        let a = f64::from(k) * std::f64::consts::TAU / 72.0;
        for r in [0.0, 0.3, 0.9] {
            let seam = LevelSeam { start: Some(Point2::new(7.0 * r * a.cos(), 5.6 * r * a.sin())), exit: None, z_unread: true, kind: "2D Offset" };
            let job = || offset_picked_on(&area, &p, None, &CornerRelief::default(), &side, &seam);
            let ((ours, beside), given) = watched(|| { let ours = job(); let beside = ours.as_ref().ok().map(|t| main_of(t).into_owned()); (ours, beside) });
            match (ours, with_main(job)) {
                (Ok(ours), Ok(main)) => {
                    assert_eq!(beside.map(|t| t.moves), Some(main.moves.clone()), "{r} {k}");
                    assert_eq!(notes_but_fit(&ours), notes_but_fit(&main), "{r} {k}");
                    assert!(ours.notes.iter().any(|n| n == OFFSET_PICK_Z_UNREAD), "{:?}", ours.notes);
                    held += 1;
                    lines += usize::from(given);
                }
                (ours, main) => {
                    assert_eq!(ours, main, "{r} {k}: refused on one side only");
                    refused += 1;
                }
            }
        }
    }
    assert!(refused > 5 && held > 5 && lines > 5, "control: {refused} refused, {held} held, {lines} with lines");
}

/// A protected square post, 2 mm wide.
fn post(d: f64) -> AvoidSpec {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut tris = vec![Triangle::new(p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0)), Triangle::new(p(-1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0))];
    for (u, v) in [((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))] {
        let low = |q: (f64, f64)| Point3::new(q.0, q.1, -3.0);
        tris.extend([Triangle::new(low(u), low(v), p(v.0, v.1)), Triangle::new(low(u), p(v.0, v.1), p(u.0, u.1))]);
    }
    let cutter = Cutter::flat(&crate::tools::ToolGeom { radius: 0.5 * d, nose_radius: 0.0, flute_len: 22.0, shank_radius: 0.5 * d, shank_len: 40.0, holder_radius: 10.0, holder_len: 25.0 });
    AvoidSpec { items: vec![AvoidItem { label: "post".into(), tris, edges: vec![] }], cutter, clearance: 0.05 }
}
// A 2D Adaptive with a "Do not touch" item, in a pocket where rings stand
// in for its plan: the clearance step and its note are in the path of main
// that is kept beside the one with the lines.
#[test]
fn the_keep_out_step_of_a_2d_adaptive_is_made_on_both_paths() {
    let wall = (0..48).map(|k| std::f64::consts::TAU * f64::from(k) / 48.0).map(|t| Point2::new(4.6 * t.cos(), 4.6 * t.sin())).collect();
    let area = Loop::new(wall).and_then(|l| Region::new(vec![l])).unwrap_or_else(|e| panic!("{e}"));
    let p = PocketParams { tool_diameter: 2.0, stepover: 0.8, optimal_load: 0.5, helix_radius: 0.8, top_z: 1.0, stepdown: 1.0, retract_z: Some(3.0), ..params(PocketStrategy::Adaptive) };
    let job = || adaptive_spiral_avoid(&area, &p, &post(2.0), &CornerRelief::default()).unwrap_or_else(|e| panic!("{e}"));
    let ((ours, beside), lines) = watched(|| { let ours = job(); let beside = main_of(&ours).into_owned(); (ours, beside) });
    let main = with_main(job);
    assert!(lines && ours.moves.len() > main.moves.len(), "control: arcs go back to lines");
    assert!(beside.moves == main.moves && main.notes.starts_with(&beside.notes), "{:?} for {:?}", beside.notes, main.notes);
    assert!(beside.notes.last().is_some_and(|n| n.starts_with("Do not touch")), "{:?}", beside.notes);
    assert_eq!(notes_but_fit(&ours), notes_but_fit(&main));
}
