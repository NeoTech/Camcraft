//! #8273: a 2D Contour that goes down on an arc starts in the middle of a straight side where that is better. Each job here is generated through
//! the application, and its path is held against the one with the usual start, which `collect_job` and `run_job` give.
//!
//! Gate map: covers app::operation (generate::side_start, generate::run_job, member) over camcraft_motion::{ways_down, machining2d::contour}.
//! Provenance: the job of the issue, the jobs of a review of this change, and our own outlines. No vendor material consulted.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, DxfOptions, GenerateOperation, History, ImportDxf, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::links::{Link, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, HeightReference, OpParams, SrcRef};
use camcraft_app::schema::{Location, PatternKind};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

#[path = "contour_arc_side/jobs.rs"]
mod jobs;

use jobs::{Job, chamfered, l_shape, notched, round};

const OP: &str = "Contour";

/// The path with the usual start, and the one that the command gives.
fn both(w: &World, h: &mut History) -> (Toolpath, Toolpath) {
    let op = model::operation_of(w, &model::find_by_name(w, OP).expect("the operation")).expect("its data");
    let (usual, _) = operation::collect_job(w, &op, OP).and_then(operation::run_job).expect("the usual path");
    (usual, generate(w, h, OP))
}

fn generate(w: &World, h: &mut History, op: &str) -> Toolpath {
    h.execute(w, GenerateOperation::new(w, op).expect("a path"));
    model::toolpath_of(w, &model::find_by_name(w, op).expect("the operation")).expect("a cached path").path.clone()
}

fn is_chords(t: &Toolpath) -> bool {
    t.notes.iter().any(|n| n.contains("posted as chords"))
}

/// The arcs down in the plane of Z and an axis.
fn arcs(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.to.z < m.from.z && m.arc.is_some_and(|a| !a.plane.is_xy())).count()
}

/// Jobs in which the usual path goes down over air only, or on arcs. With a start on a straight side and no look at the stock, each of them goes
/// straight down into stock: 4 mm in the first one and the pocket, and up to 9.7 mm in the others.
fn over_air() -> Vec<(&'static str, Job)> {
    let job = |outline, d: f64, past, depth: f64, stepdown: f64, climb, lead| Job { outline, d, past, depth, stepdown, climb, lead, ..Job::plate() };
    let with = |j: Job, f: fn(&mut Job)| { let mut j = j; f(&mut j); j };
    vec![
        ("a rounded block", rounded_block()),
        ("a pocket with chamfers", Job { side: Side::Inside, ..job(chamfered(60.0, 27.3, 5.0), 12.0, [20.0; 4], 12.0, 6.0, false, Lead::Perpendicular { length: 10.0 }) }),
        ("a notch, and an arc of 10 degrees", with(job(notched(), 10.0, [12.0, 14.0, 4.0, 8.0], 12.0, 6.0, false, Lead::Arc { radius: 3.0 }), |j| {
            (j.entry, j.links.transition, j.links.approach.arc_sweep, j.links.approach.ext_in) = (Entry3D::Ramp, Some(Entry3D::Arc), 10.0, 4.0);
        })),
        ("an L shape", with(job(l_shape(), 10.0, [30.0, 4.0, 6.5, 12.0], 12.0, 5.0, true, Lead::Tangential { radius: 5.0 }), |j| {
            (j.links.level, j.links.approach.ext_in) = (Link::Clearance, 4.0);
        })),
        ("an arc first, and a plunge to each lower level", with(job(l_shape(), 12.0, [8.0, 12.0, 6.5, 3.0], 30.0, 5.0, false, Lead::Arc { radius: 6.0 }), |j| {
            (j.links.level, j.links.transition) = (Link::Clearance, Some(Entry3D::Plunge));
            (j.links.approach.arc_sweep, j.links.approach.arc_radius) = (30.0, 10.0);
        })),
    ]
}

/// 24 x 40 with corners R8. The stock ends 8 mm past it at Y minus, where the usual path goes down. Past the two long sides it stands 30 mm wide.
fn rounded_block() -> Job {
    let mut links = Links { level: Link::Retract, transition: Some(Entry3D::Plunge), ..Links::PLANAR };
    links.approach.ext_in = 4.0;
    Job { outline: round(24.0, 40.0, 8.0), d: 10.0, past: [30.0, 30.0, 8.0, 8.0], depth: 12.0, stepdown: 4.0, climb: false, lead: Lead::Perpendicular { length: 5.0 }, links, ..Job::plate() }
}

#[test]
fn a_path_that_goes_down_over_air_does_not_go_down_into_stock() {
    for (what, job) in over_air() {
        let (w, mut h) = job.open();
        let (usual, posted) = both(&w, &mut h);
        assert!(is_chords(&usual), "{what}: {:?}", usual.notes);
        assert_eq!(job.ways_down(&usual), [], "{what}: the usual path");
        assert_eq!(job.ways_down(&posted), [], "{what}");
    }
}

/// In the middle of a block the arc of each lower level starts over stock that the level above did not cut, on a corner as on a side.
#[test]
fn each_level_of_the_reported_plate_goes_down_on_one_arc() {
    for climb in [true, false] {
        for level in [Link::Retract, Link::Clearance, Link::Auto] {
            let job = Job { climb, links: Links { level, ..Links::PLANAR }, ..Job::plate() };
            let (w, mut h) = job.open();
            let (usual, posted) = both(&w, &mut h);
            assert!(is_chords(&usual) && arcs(&usual) == 0, "{:?}", usual.notes);
            assert!(!is_chords(&posted) && arcs(&posted) == 4, "{level:?}: {:?}", posted.notes);
            let sum = |t: &Toolpath| job.ways_down(t).iter().fold((0.0, 0.0_f64), |(all, far), (deep, f)| (all + deep, far.max(*f)));
            let (old, new) = (sum(&usual), sum(&posted));
            assert!(new.0 <= old.0 + 0.1 && new.1 <= old.1 + 0.1, "{level:?} climb {climb}: {old:?} -> {new:?}");
        }
    }
}

/// Another entry first, and the arc between the levels only.
#[test]
fn an_arc_between_the_levels_counts_too() {
    let links = Links { level: Link::Retract, transition: Some(Entry3D::Arc), ..Links::PLANAR };
    let job = Job { entry: Entry3D::Plunge, links, ..Job::plate() };
    let (w, mut h) = job.open();
    let (usual, posted) = both(&w, &mut h);
    assert!(is_chords(&usual) && !is_chords(&posted) && arcs(&posted) >= 3, "{:?}", posted.notes);
}

/// The stock ends 2 mm past the lower side, where the usual start is, and stands wide past the upper one. The upper side comes first, and the
/// way down there is into stock.
#[test]
fn the_second_side_is_tried_too() {
    let job = Job { climb: false, past: [20.0, 20.0, 2.0, 20.0], ..Job::plate() };
    let (w, mut h) = job.open();
    let (usual, posted) = both(&w, &mut h);
    assert!(is_chords(&usual) && !is_chords(&posted));
    assert_eq!((job.ways_down(&usual), job.ways_down(&posted)), (vec![], vec![]));
}

/// One level, so no path goes straight down into stock. The stock ends 2 mm past the lower side, and the usual arc is over air. The upper side
/// comes first, and the arc there would be in stock, with its steep start. So the ring starts on the lower side.
#[test]
fn an_arc_over_air_does_not_go_into_stock() {
    let job = Job { climb: false, past: [20.0, 20.0, 2.0, 20.0], depth: 4.0, stepdown: 4.0, ..Job::plate() };
    let (w, mut h) = job.open();
    let (usual, posted) = both(&w, &mut h);
    assert!(is_chords(&usual) && !is_chords(&posted));
    let down = posted.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("the first way down").from;
    assert!(down.y < -33.0, "{down:?}");
}

/// The usual path goes down in the cut of an operation ahead, and the way down at the side is into stock. With nothing ahead both are into stock.
#[test]
fn a_way_down_into_the_cut_of_an_operation_ahead_stays() {
    let job = Job::plate();
    let (w, mut h) = job.open();
    let (usual, alone) = both(&w, &mut h);
    assert!(!is_chords(&alone));
    let first = usual.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("the first way down").from;
    let (w, mut h) = job.open_after(Some((first.x, first.y)));
    let ahead = model::toolpath_of(&w, &model::find_by_name(&w, "First").expect("First")).expect("its path").path.clone();
    let (usual, posted) = both(&w, &mut h);
    assert_eq!(job.ways_down_after(Some((&ahead, 12.0)), &usual), []);
    assert_eq!(job.ways_down_after(Some((&ahead, 12.0)), &posted), []);
}

/// The rounded block keeps its start, because the side stands in stock. An operation ahead that cuts that stock lets it go there.
#[test]
fn the_cut_of_an_operation_ahead_opens_a_side() {
    let job = rounded_block();
    let (w, mut h) = job.open();
    assert!(is_chords(&both(&w, &mut h).1));
    let (w, mut h) = job.open_after(Some((30.0, 0.0)));
    let (usual, posted) = both(&w, &mut h);
    assert!(is_chords(&usual) && !is_chords(&posted), "{:?}", posted.notes);
}

/// Each of these keeps the usual path of the plate, which has chords: the tabs are measured from the start, and the copies of a folder can stand
/// over other stock.
#[test]
fn a_start_that_something_else_has_a_say_in_stays() {
    let jobs = [("tabs", Job { tabs: 2, ..Job::plate() }), ("folder", Job::plate())];
    for (what, job) in jobs {
        let (w, mut h) = job.open();
        if what == "folder" {
            let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 5.0 };
            h.execute(&w, CreatePatternFolder::new(&w, &row, Default::default(), &[OP.to_owned()]).expect("a folder"));
        }
        let (usual, posted) = both(&w, &mut h);
        assert!(is_chords(&usual), "{what}: {:?}", usual.notes);
        assert_eq!(posted.moves, usual.moves, "{what}");
    }
}

/// A contour round the stock itself goes down beside it, on a corner as on a side.
#[test]
fn a_contour_of_the_stock_reads_that_stock() {
    let (w, mut h) = Job::plate().open();
    h.execute(&w, CreateOperation::new(&w, "Round the stock", "Tool of Contour", SrcRef::Stock, Job::plate().params()).expect("the operation"));
    let op = model::operation_of(&w, &model::find_by_name(&w, "Round the stock").expect("the operation")).expect("its data");
    let (usual, _) = operation::collect_job(&w, &op, "Round the stock").and_then(operation::run_job).expect("the usual path");
    assert!(is_chords(&usual), "{:?}", usual.notes);
    assert!(!is_chords(&generate(&w, &mut h, "Round the stock")));
}

/// A tool that does not cut at its centre: a refusal stays one, and a path that posts is not lost where the side is refused.
#[test]
fn a_refusal_of_the_usual_path_stays_and_one_of_the_side_does_not_count() {
    let refused = Job { cuts_at_its_centre: false, ..Job::plate() };
    let (w, _) = refused.open();
    let op = model::operation_of(&w, &model::find_by_name(&w, OP).expect("the operation")).expect("its data");
    let usual = operation::collect_job(&w, &op, OP).and_then(operation::run_job).expect_err("the usual path is refused").to_string();
    assert!(usual.contains("not centre-cutting"), "{usual}");
    let posted = GenerateOperation::new(&w, OP).err().expect("refused").to_string();
    assert!(posted.contains(&usual), "{posted}");
    let over_air = Job { cuts_at_its_centre: false, ..rounded_block() };
    let (w, mut h) = over_air.open();
    let (usual, posted) = both(&w, &mut h);
    assert!(is_chords(&usual));
    assert_eq!(posted.moves, usual.moves);
}
