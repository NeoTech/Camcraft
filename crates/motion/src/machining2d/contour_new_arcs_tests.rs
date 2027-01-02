//! Pins of `new_arcs` (#8738): in a job of the app the generator gives the lines, and
//! the arcs go into the complete path. Provenance: our own test geometry.

use super::super::super::contour::ContourParams;
use super::super::tests::{block, cut, params, rings, round, spec, span};
use super::super::{refit, xy};
use super::*;
use crate::cl::MoveKind;
use crate::geometry::Point3;

/// A cut of 60 lines on each of two levels, and the same with its new arcs.
fn two() -> (Toolpath, Toolpath) {
    let mut path = cut(&round(0.0, 128)[20..=80], 5.0);
    path.moves.extend(cut(&round(0.0, 128)[20..=80], 0.0).moves);
    let arcs = refitted(&path);
    assert!(arcs.moves.iter().filter(|m| m.arc.is_some()).count() >= 2 && arcs.moves.len() < 16);
    (path, arcs)
}

/// The path that the generator gives for `path`, in the run `job` or in none.
fn plan(path: &Toolpath, job: Option<&NewArcs>) -> Toolpath {
    let p: ContourParams = params(0.01);
    let mut known = rings(0.0, &p);
    known.read(5.0, &round(0.0, 128), &p);
    let items = spec(vec![block([90.0, 0.0, -5.0], [95.0, 5.0, 20.0])]);
    refit(path.clone(), &known, &p, job.map_or(Beside::from(&items), |j| j.beside(&items)))
}

fn refitted(path: &Toolpath) -> Toolpath {
    plan(path, None)
}

/// A run in which `path` was planned.
fn planned(path: &Toolpath) -> NewArcs {
    let job = NewArcs::default();
    assert_eq!(&plan(path, Some(&job)), path, "the plan has the lines");
    job
}

#[test]
fn a_job_gets_its_new_arcs_at_the_end() {
    let (path, arcs) = two();
    let job = planned(&path);
    assert!(!job.any());
    assert_eq!((job.given(path.clone()), job.any()), (arcs.clone(), true));
    // What the app puts round the cuts stays, and the spans move with it.
    let link = Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 15.0), Point3::new(9.0, 0.0, 15.0), None);
    let round = |t: &Toolpath, at: usize| {
        let mut t = t.clone();
        t.moves.insert(0, link);
        t.moves.push(link);
        t.comps = vec![span(at, at)];
        t.notes = vec!["a note".into()];
        t
    };
    assert_eq!(job.given(round(&path, 125)), round(&arcs, arcs.moves.len() + 1));
}

#[test]
fn an_arc_may_take_the_first_and_the_last_line_of_its_cut() {
    let (path, arcs) = two();
    let arc = arcs.moves.iter().copied().find(|m| m.arc.is_some()).expect("an arc");
    let whole = |at| Swap { at, end: at + 60, arc };
    let job = NewArcs::default();
    job.keep(&path, &[whole(1), whole(63)]);
    assert_eq!(job.given(path.clone()).moves, [path.moves[0], arc, path.moves[61], path.moves[62], arc, path.moves[123]]);
}

#[test]
fn a_cut_with_other_lines_gets_no_arc() {
    let (path, arcs) = two();
    // The last line of the first cut is gone: only the second one gets its arcs.
    let mut less = path.clone();
    less.moves.remove(60);
    let got = planned(&path).given(less.clone());
    let end = arcs.moves.iter().rposition(|m| m.kind == MoveKind::Plunge).expect("a second cut");
    assert!(got.moves[..61] == less.moves[..61] && got.moves[61..] == arcs.moves[end..]);
    let mut other = path.clone();
    other.moves.iter_mut().for_each(|m| m.feed = m.feed.map(|f| f + 1.0));
    let job = planned(&path);
    assert_eq!((job.given(other.clone()), job.any()), (other, false));
    let job = NewArcs::default();
    assert_eq!((job.given(path.clone()), job.any()), (path, false), "no arc was made");
}

/// The chains of a job come in any order, and one can be planned again with other
/// inputs. An older plan gives nothing to a newer one that has the lines.
#[test]
fn plans_that_do_not_agree_on_a_cut_give_it_the_lines_in_each_order() {
    let (path, arcs) = two();
    let arc = arcs.moves.iter().copied().find(|m| m.arc.is_some()).expect("an arc");
    let (one, two) = (|| Swap { at: 1, end: 61, arc }, || Swap { at: 63, end: 123, arc });
    let plans: [&dyn Fn() -> Vec<Swap>; 3] = [&|| vec![one(), two()], &|| vec![two()], &|| vec![one(), two()]];
    let made = |order: [usize; 3]| {
        let job = NewArcs::default();
        order.iter().for_each(|&k| job.keep(&path, &plans[k]()));
        job.given(path.clone()).moves
    };
    let only_two = splice(&path, &[two()]).moves;
    for order in [[0, 1, 2], [1, 0, 2], [0, 2, 1]] {
        assert_eq!(made(order), only_two, "{order:?}");
    }
    assert_eq!(made([0, 2, 2]), splice(&path, &[one(), two()]).moves, "the same said two times");
}

#[test]
fn a_run_without_new_arcs_has_the_lines() {
    let (path, arcs) = two();
    let none = NewArcs::none();
    assert_eq!((plan(&path, Some(&none)), none.given(path.clone()), none.any()), (path.clone(), path.clone(), false));
    assert_eq!(refitted(&path), arcs, "with no job the arcs come at once");
    assert_eq!(xy(arcs.moves[0].to), round(0.0, 128)[20]);
}
