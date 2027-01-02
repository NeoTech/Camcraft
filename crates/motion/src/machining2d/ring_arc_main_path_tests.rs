//! Pins that the path of `main` that `or_main` posts is the one that the
//! emitter makes by itself with the fit of `main` (#9276): each move with
//! its feed, and each note. And that the keep-out emitter plans each level
//! once for the two runs (`Kept`).
//! Provenance: our own fixtures (a circle with a cosine wave on it).

use std::cell::Cell;

use super::*;
use crate::geo2d::{Loop, Point2};
use crate::cl::MoveKind;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::level_rings::ring_plan;
use crate::machining2d::pass_start::StartSide;
use crate::machining2d::pocket::{PocketStrategy, non_sliver_center};
use crate::machining3d::LevelSeam;
use crate::verify::{AvoidItem, Cutter};

/// A pocket with `n` wall vertices on the radius `r (1 + a cos(k t))`.
fn wavy(n: usize, k: f64, a: f64, r: f64) -> Region {
    let at = |t: f64| (r * (1.0 + a * (k * t).cos()), t);
    let wall = (0..n).map(|i| at(std::f64::consts::TAU * i as f64 / n as f64)).map(|(r, t)| Point2::new(r * t.cos(), r * t.sin())).collect();
    let Ok(pocket) = Loop::new(wall).and_then(|l| Region::new(vec![l])) else { panic!("region") };
    pocket
}

/// A 3 mm tool that cuts three levels, to Z -3.
pub(super) fn params(stepover: f64) -> PocketParams {
    PocketParams {
        tool_diameter: 3.0,
        stepover,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -3.0,
        stepdown: 1.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: Some(2.0),
        entry: crate::entry::Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.3,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
    }
}

/// A protected square post in the middle of the pocket, 2 mm wide to Z 0
/// and 0.8 mm wider under Z -1.5: the levels have two keep-out regions.
/// The tool has the diameter `d`.
pub(super) fn post(d: f64) -> AvoidSpec {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let mut tris = Vec::new();
    for (h, z0, z1) in [(1.0, -3.0, 0.0), (1.4, -3.0, -1.5)] {
        tris.extend([Triangle::new(p(-h, -h, z1), p(h, -h, z1), p(h, h, z1)), Triangle::new(p(-h, -h, z1), p(h, h, z1), p(-h, h, z1))]);
        for (u, v) in [((-h, -h), (h, -h)), ((h, -h), (h, h)), ((h, h), (-h, h)), ((-h, h), (-h, -h))] {
            tris.push(Triangle::new(p(u.0, u.1, z0), p(v.0, v.1, z0), p(v.0, v.1, z1)));
            tris.push(Triangle::new(p(u.0, u.1, z0), p(v.0, v.1, z1), p(u.0, u.1, z1)));
        }
    }
    let cutter = Cutter::flat(&crate::tools::ToolGeom { radius: 0.5 * d, nose_radius: 0.0, flute_len: 22.0, shank_radius: 0.5 * d, shank_len: 40.0, holder_radius: 10.0, holder_len: 25.0 });
    AvoidSpec { items: vec![AvoidItem { label: "post".into(), tris, edges: vec![] }], cutter, clearance: 0.05 }
}

/// The path of `once` by itself, with the fit of this change or with the
/// one of `main`, and what the run knows after it.
fn alone(main: bool, once: impl FnOnce() -> Result<Toolpath, GenError>) -> (Toolpath, Run) {
    let _end = End;
    RUN.set(Run { on: true, main, ..Run::default() });
    let Ok(path) = once() else { panic!("the emitter by itself") };
    (path, RUN.take())
}

/// Checks a job in which arcs go back to lines and another move changes
/// too: `posted` is the path that `once` makes with the fit of `main`.
fn is_the_one_of_main(posted: Result<Toolpath, GenError>, once: impl Fn() -> Result<Toolpath, GenError>) {
    let ((ours, run), (main, none)) = (alone(false, &once), alone(true, &once));
    assert!(!run.lines.is_empty() && none.lines.is_empty(), "control: arcs went back to lines, and none with the fit of main");
    assert!(!moves_for_arcs(&ours, &main, &run.lines), "control: another move changes too");
    let Ok(posted) = posted else { panic!("the path under or_main") };
    assert!(posted.moves == main.moves, "{} moves for the {} of main", posted.moves.len(), main.moves.len());
    assert_eq!((posted.notes, posted.cycles), (main.notes, main.cycles));
}

// A pocket (seed 1853 of the random ones, blended, on three levels): the
// second run gets the walks and the parameters of the first.
#[test]
fn the_pocket_path_of_main_is_the_one_that_main_makes() {
    let ((wall, p), side) = (super::set::job(1853), StartSide::default());
    let p = PocketParams { bottom_z: -3.0, ..p };
    let Some(pocket) = super::set::region(&wall) else { panic!("region") };
    let Ok(center) = non_sliver_center(&pocket, 0.5 * p.tool_diameter) else { panic!("center") };
    let Ok((passes, _)) = ring_plan(&pocket, &center, &p, p.strategy, &side) else { panic!("rings") };
    let walks = PocketWalks {
        center: &center,
        entry_area: None,
        links_center: &center,
        strategy: p.strategy,
        passes,
        room: None,
        joins: Vec::new(),
        feed_scales: Vec::new(),
        hold_crossings: true,
        holes: &[],
        corner_reliefs: &[],
        cleared_links: false,
        ring_links: None,
        air: None,
        seam: LevelSeam::default(),
        stock_footprint: None,
        blend_stock: p.blend_turns.then_some(&pocket),
    };
    let b = || PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    is_the_one_of_main(emit_pocket_passes(b(), &p, walks.clone()), || emit_passes_once(b(), &p, walks.clone()));
}

// The keep-out emitter (seed 20): the second run gets the parameters of the first,
// and what it takes from the first is what it plans by itself, level by
// level (the two upper levels and the two lower ones keep out of two
// regions).
#[test]
fn the_keep_out_path_of_main_is_the_one_that_main_makes() {
    let ((wall, p), side) = (super::set::job(20), StartSide::default());
    let (p, post) = (PocketParams { bottom_z: -3.0, ..p }, post(p.tool_diameter));
    let Some(pocket) = super::set::region(&wall) else { panic!("region") };
    let Ok(center) = non_sliver_center(&pocket, 0.5 * p.tool_diameter) else { panic!("center") };
    let src = AvoidSource::Plain { region: &pocket, side: &side, holes: &[], seam: LevelSeam::default() };
    let notes = || vec!["a note before the first level".to_string(), "and another one".to_string()];
    let posted = pocket_avoid_over(&center, &p, notes(), false, &[], &post, src);
    assert!(posted.as_ref().is_ok_and(|t| t.notes.starts_with(&notes())), "the notes from before the levels stay");
    is_the_one_of_main(posted, || {
        pocket_avoid_over_once(&center, &p, notes(), false, &[], &post, src, &Kept::default())
    });
}

// What the plan of a level says (here the 2D Adaptive plan, of the load
// that it reached) is in the notes of the path.
#[test]
fn the_notes_of_a_level_plan_stay_in_the_path() {
    let (pocket, side, post) = (wavy(48, 5.0, 0.04, 8.0), StartSide::default(), post(3.0));
    let p = PocketParams { strategy: PocketStrategy::Adaptive, bottom_z: -1.0, ..params(0.9) };
    let Ok(center) = non_sliver_center(&pocket, 1.5) else { panic!("center") };
    let src = AvoidSource::Plain { region: &pocket, side: &side, holes: &[], seam: LevelSeam::default() };
    let Ok(path) = pocket_avoid_over(&center, &p, Vec::new(), false, &[], &post, src) else { panic!("path") };
    assert!(path.notes.iter().any(|n| n.contains("adaptive: worst planned load")), "{:?}", path.notes);
}

// A step of the plan runs in the first run only. In the second run each
// turn gives what the same turn gave in the first; a turn past the kept
// ones is planned, and an error is never kept.
#[test]
fn a_step_that_the_first_run_kept_is_not_planned_again() {
    let (once, planned) = (Once::<usize>::default(), Cell::new(0));
    let plan = || once.get(|| Ok::<_, ()>(planned.replace(planned.get() + 1)));
    let made = or_main(|| {
        line_for_arc(Point2::new(0.0, 0.0), Point2::new(1.0, 0.0), Point2::new(0.0, 0.0), true);
        let turns = [plan(), plan(), plan()].map(|t| t.map_or(0.0, |k| k as f64));
        let to = Point3::new(turns[0], turns[1], turns[2]);
        Ok(Toolpath::new(vec![Move::new(MoveKind::Rapid, if main_fit() { to } else { Point3::new(9.0, 9.0, 9.0) }, to, None)]))
    });
    let Ok(made) = made else { panic!("path") };
    assert!(made.moves[0].from == Point3::new(0.0, 1.0, 2.0) && planned.get() == 3, "the second run took the three of the first: {:?}", made.moves);
    RUN.set(Run { on: true, main: true, ..Run::default() });
    let more = [plan(), plan()];
    RUN.set(Run::default());
    assert_eq!((more, planned.get()), ([Ok(3), Ok(4)], 5), "a turn that the first run did not have");
    let once = Once::<usize>::default();
    assert_eq!(once.get(|| Err("no plan")), Err("no plan"));
    assert_eq!(once.get(|| Ok::<_, ()>(7)), Ok(7));
    RUN.set(Run { on: true, main: true, ..Run::default() });
    let second = once.get(|| Ok::<_, ()>(9));
    RUN.set(Run::default());
    assert_eq!(second, Ok(7), "the error is not kept");
}
