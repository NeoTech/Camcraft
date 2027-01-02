//! #9456: the path of the tool in the 3D playback, with no UI: the runs of
//! a program at each place of the playhead, the chords of an arc, the moves
//! that a long program shows, and a part at an A index. Also the eye that
//! looks at the part from a stated side, which the view cube uses.
//!
//! Gate map: covers camcraft-simview src/playback/path.rs and the
//! `look_from` of src/playback/camera.rs.
//!
//! Provenance: our own fixtures; RS-274 / ISO 841 for the A axis.

use camcraft_gcode::IndexedA;
use camcraft_sim::geometry::Point3;
use camcraft_simview::play_seed::seed;
use camcraft_simview::playback::{Camera, PATH_CHORDS, Path, Playback, Stage};

use super::indexed_play::TWO_SLOTS;
use super::viewer::args;
use super::{program, tmp, TOOLS};

fn play(name: &str, nc: &str, indexed: Option<IndexedA>) -> Playback {
    let mut a = args(&tmp(name, nc), TOOLS);
    a.indexed_a = indexed;
    Playback::new(seed(&a).expect("the program seeds"))
}

/// A point in whole mm.
fn whole(p: &Point3) -> [i32; 3] {
    [p.x.round() as i32, p.y.round() as i32, p.z.round() as i32]
}

/// Each run of `path` as whether it is a rapid, its stage, and its points
/// from the second one, in whole mm.
fn runs(path: &Path) -> Vec<(bool, Stage, Vec<[i32; 3]>)> {
    path.runs.iter().map(|run| (run.rapid, run.stage, run.points.iter().skip(1).map(whole).collect())).collect()
}

#[test]
fn the_runs_are_the_moves_by_their_kind_and_by_their_place_to_the_playhead() {
    // The slot program: a rapid to X-30 Z10, a rapid to Z2, a feed to Z-2, a feed to X30, a rapid to Z10.
    let p = play("path-runs.nc", &program(""), None);
    let (over, down, in_cut, cut, up) = ([-30, 0, 10], [-30, 0, 2], [-30, 0, -2], [30, 0, -2], [30, 0, 10]);
    // At the start the first move is in hand. The two feeds that follow each other are one run.
    let start = p.path_at(0);
    assert_eq!(runs(&start), [(true, Stage::Now, vec![over]), (true, Stage::ToCome, vec![down]), (false, Stage::ToCome, vec![in_cut, cut]), (true, Stage::ToCome, vec![up])]);
    assert_eq!((start.moves.clone(), start.total, start.note()), (0..5, 5, None));
    // A run starts where the run before it ends.
    for pair in start.runs.windows(2) {
        assert_eq!(pair[0].points.last(), pair[1].points.first());
    }
    // On the slot: the plunge is done, and the slot is a run of its own.
    assert_eq!(runs(&p.path_at(3)), [(true, Stage::Done, vec![over, down]), (false, Stage::Done, vec![in_cut]), (false, Stage::Now, vec![cut]), (true, Stage::ToCome, vec![up])]);
    // At the end, and past it, each move is done.
    let done = [(true, Stage::Done, vec![over, down]), (false, Stage::Done, vec![in_cut, cut]), (true, Stage::Done, vec![up])];
    assert_eq!(runs(&p.path_at(5)), done);
    assert_eq!(runs(&p.path_at(99)), done);
    // The path does not move the playhead.
    assert_eq!(p.transport.position(), 0.0);
}

#[test]
fn an_arc_is_a_run_of_chords_on_its_circle_with_the_ends_of_the_program() {
    // In the slot, at its end: a half circle of radius 10 about X20 Y0, a quarter circle of radius 5, and a full circle of radius 4.
    let arcs = "G2 X10. Y0. I-10. J0. F600.\nG2 X5. Y5. I0. J5.\nG2 I-4. J0.\n";
    let p = play("path-arcs.nc", &program(arcs), None);
    // Move 4 is the half circle. A chord has 7.5 degrees at the most: 24 chords.
    let path = p.path_at(4);
    let half = path.runs.iter().find(|run| run.stage == Stage::Now).expect("the move in hand");
    assert_eq!((half.rapid, half.points.len()), (false, 25));
    assert_eq!((half.points[0], half.points[24]), (Point3::new(30.0, 0.0, -2.0), Point3::new(10.0, 0.0, -2.0)));
    for point in &half.points {
        let radius = (point.x - 20.0).hypot(point.y);
        assert!((radius - 10.0).abs() < 1e-9 && point.z == -2.0 && point.y <= 1e-12, "{point:?} is not on the lower half of the circle");
    }
    // A point of the path is where the tool is at that part of the move.
    let tip = p.tool_at(4, 0.5).expect("a tool").tip;
    assert_eq!(half.points[12], tip);
    assert!((tip.x - 20.0).abs() < 1e-9 && (tip.y + 10.0).abs() < 1e-9, "{tip:?}");
    // The quarter circle has 12 chords, and the full circle has two halves of 24.
    let chords = |at: usize| p.path_at(at).runs.iter().find(|run| run.stage == Stage::Now).map(|run| run.points.len() - 1);
    assert_eq!([chords(5), chords(6), chords(7)], [Some(12), Some(24), Some(24)]);
    // The same quarter the long way is three quarters of a circle: 36 chords.
    let long = play("path-long-way.nc", &program("G2 X10. Y0. I-10. J0. F600.\nG3 X5. Y5. I0. J5.\n"), None);
    assert_eq!(long.path_at(5).runs.iter().find(|run| run.stage == Stage::Now).map(|run| run.points.len() - 1), Some(36));
    // A half circle that ends a hair past the half turn has 24 chords also: a last digit of its sweep adds no chord.
    let hair = play("path-hair.nc", &program("G2 X10. Y0.000000000001 I-10. J0. F600.\n"), None);
    assert_eq!(hair.path_at(4).runs.iter().find(|run| run.stage == Stage::Now).map(|run| run.points.len() - 1), Some(24));
    // The feeds follow each other: when they are done they are one run, from the plunge to the end of the full circle.
    let done = p.path_at(usize::MAX);
    let feed = done.runs.iter().find(|run| !run.rapid).expect("a feed");
    assert_eq!(feed.points.len(), 1 + 1 + 1 + 24 + 12 + 24 + 24);
    assert_eq!(feed.points.last(), Some(&Point3::new(5.0, 5.0, -2.0)));
}

#[test]
fn a_long_program_shows_the_moves_about_the_playhead_and_says_so() {
    // 7000 short feeds at the end of the slot, to and fro, between its 4 moves and the rapid up: 7005 moves.
    let steps: String = (0..7000).map(|i| format!("G1 X{:.3}\n", 29.5 + f64::from(i % 2) * 0.5)).collect();
    let p = play("path-long.nc", &program(&steps), None);
    let total = p.transport.total();
    assert_eq!(total, 7005);
    let shown = |at: usize| {
        let path = p.path_at(at);
        let chords: usize = path.runs.iter().map(|run| run.points.len() - 1).sum();
        assert_eq!((chords, path.total), (path.moves.len(), total), "each move is a straight line");
        (path.moves.clone(), path.note())
    };
    let note = |from: usize, to: usize| Some(format!("The path shows the moves {from} to {to} of 7005, about the playhead."));
    // At the start: the first moves. At the end: the last ones. Between: half before the playhead and half after it.
    assert_eq!(shown(0), (0..PATH_CHORDS, note(1, 6000)));
    assert_eq!(shown(total), (1005..7005, note(1006, 7005)));
    assert_eq!(shown(3500), (500..6500, note(501, 6500)));
    // Near an end the other side has what is left.
    assert_eq!(shown(100), (0..6000, note(1, 6000)));
    assert_eq!(shown(6900), (1005..7005, note(1006, 7005)));
    // The move in hand is in the path at each place.
    for at in [0, 100, 3500, 6900, 7004] {
        let path = p.path_at(at);
        assert_eq!(path.runs.iter().filter(|run| run.stage == Stage::Now).count(), 1, "move {at}");
        assert!(path.moves.contains(&at), "move {at} is not in {:?}", path.moves);
    }
}

#[test]
fn a_move_that_was_made_at_another_index_turns_with_the_part() {
    // The slot at A0 and a lift to Z50, then a slot at A90 (moves 5 to 9), then the part goes back to A0.
    let p = play("path-turned.nc", &program(TWO_SLOTS), Some(IndexedA { reversed: false }));
    assert_eq!((p.index_a(3), p.index_a(8), p.index_a(10)), (0.0, 90.0, 0.0));
    let feeds = |at: usize, stage: Stage| -> Vec<Vec<[i32; 3]>> {
        let path = p.path_at(at);
        runs(&path).into_iter().filter(|(rapid, at, _)| !rapid && *at == stage).map(|(.., points)| points).collect()
    };
    // With the part at A0 the first slot is where the program made it.
    assert_eq!(feeds(3, Stage::Now), [vec![[30, 0, -2]]]);
    // With the part at A90 the top of the stock is turned to the back, at Y0: the slot at Z-2 is at Y-2.
    assert_eq!(feeds(8, Stage::Done), [vec![[-30, -2, 0], [30, -2, 0]], vec![[-30, -5, 18]]]);
    // The slot in hand is at the words of the program, as the tool is.
    assert_eq!(feeds(8, Stage::Now), [vec![[30, -5, 18]]]);
    assert_eq!(p.tool_at(8, 1.0).map(|tool| tool.tip), Some(Point3::new(30.0, -5.0, 18.0)));
    // With the part at A0 again, the slot that was made at A90 is in the front face of the part, which was turned up: at Y-18 Z-5.
    assert_eq!(feeds(10, Stage::Done), [vec![[-30, 0, -2], [30, 0, -2]], vec![[-30, -18, -5], [30, -18, -5]]]);
    // The lift of the first slot turned with the part, and the tool did not. The path has a gap at the index: the
    // lift ends at Y50, and the next rapid starts where the tool is, at Z50. The two are not one run.
    let path = p.path_at(8);
    let rapids: Vec<_> = path.runs.iter().filter(|run| run.rapid && run.stage == Stage::Done).collect();
    assert_eq!(rapids.len(), 3, "{:?}", runs(&path));
    assert_eq!((rapids[1].points.last().map(whole), rapids[2].points.first().map(whole)), (Some([30, 50, 0]), Some([30, 0, 50])));
    assert!(path.runs.iter().all(|run| run.points.len() >= 2), "{:?}", runs(&path));
}

#[test]
fn the_eye_looks_from_a_stated_side_at_the_same_point_from_the_same_distance() {
    let mut camera = Camera::fit(Point3::new(-40.0, -20.0, -10.0), Point3::new(40.0, 20.0, 0.0), 1.5);
    let (target, distance) = (camera.target, camera.distance);
    camera.look_from(0.5, 0.25);
    assert_eq!((camera.azimuth, camera.elevation, camera.target, camera.distance), (0.5, 0.25, target, distance));
    // The eye is at that side of the point: to +X, a little to +Y, and over it.
    let eye = camera.preview().expect("an eye").eye;
    assert!(eye.x > target.x && eye.y > target.y && eye.y - target.y < eye.x - target.x && eye.z > target.z, "{eye:?} {target:?}");
    // The elevation stops where an orbit stops: short of straight over the point, and of straight under it.
    camera.look_from(1.0, 9.0);
    let top = camera.elevation;
    camera.orbit(0.0, 9.0);
    assert!(top > 1.5 && top < std::f64::consts::FRAC_PI_2 && camera.elevation == top && camera.azimuth == 1.0, "{camera:?}");
    camera.look_from(1.0, -9.0);
    assert_eq!(camera.elevation, -top);
    // A number that is not finite changes nothing.
    let before = camera;
    camera.look_from(f64::NAN, 0.0);
    camera.look_from(0.0, f64::INFINITY);
    assert_eq!(camera, before);
}
