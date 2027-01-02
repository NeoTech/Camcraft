//! #9561: the helix of a V2 2D Adaptive and of a V2 Trochoidal Slot starts at
//! or under the clearance plane, over the stock, and never steeper than the
//! ramp angle. A helix that starts there already keeps its angle to the bit.

use super::*;
use crate::machining2d::adaptive_method::AdaptiveMethod;
use crate::machining2d::adaptive_v2::adaptive_v2;
use crate::machining2d::trochoid_slot::{TrochoidParams, TrochoidReturn};
use crate::machining2d::trochoid_v2::trochoid_v2;
use camcraft_pathkernel::entry::ExactHelix;

/// The heights of a job: its stock top, its clearance plane and its levels.
struct Job<'a> {
    top: f64,
    clearance: f64,
    floors: &'a [f64],
}

/// The start Z of the kernel's helix of `radius` at the typed `angle` over
/// `floor`: what the planners made before #9561.
fn typed_start(radius: f64, angle: f64, job: &Job, floor: f64) -> f64 {
    let over = job.top + (job.clearance - job.top).min(0.5) - floor;
    floor + ExactHelix::new(Point2::new(0.0, 0.0), radius, angle, 0.0, over, 0.0, true).expect("helix").start_depth()
}

/// How far (degrees) the descent of an arc may read from its angle: the
/// emitted points are rounded.
const READ: f64 = 1e-4;

/// Reads `path`: no move above the clearance plane; each helix (one for each
/// floor of `job`) starts in the air and ends on its floor, no steeper than
/// `ramp`; a helix whose typed start is right has that start; the note says
/// the flattest helix. Gives the count of the helices that were lowered.
fn judge(row: &str, path: &Toolpath, job: &Job, ramp: f64, radius: f64) -> usize {
    assert!(highest(path) <= job.clearance + 1e-9, "{row}: a move at Z{} over the plane at {}", highest(path), job.clearance);
    let down = helical(path);
    // Each arc that goes on from the one before it is in the same helix.
    let starts: Vec<usize> = (0..down.len()).filter(|&i| i == 0 || down[i - 1].to != down[i].from).collect();
    assert_eq!(starts.len(), job.floors.len(), "{row}: one helix for each level");
    let (mut lowered, mut flattest) = (0, ramp);
    for (k, &floor) in job.floors.iter().enumerate() {
        let arcs = &down[starts[k]..starts.get(k + 1).copied().unwrap_or(down.len())];
        let (start, end) = (arcs[0].from.z, arcs[arcs.len() - 1].to.z);
        assert!((end - floor).abs() < 1e-9, "{row}: the helix ends at Z{end}");
        assert!(start >= job.top - 1e-9, "{row}: the helix starts at Z{start}, in the stock under Z{}", job.top);
        for m in arcs {
            let deg = descent(m);
            assert!(deg <= ramp + READ, "{row}: {deg} deg is steeper than {ramp}");
            flattest = flattest.min(deg);
        }
        let typed = typed_start(radius, ramp, job, floor);
        if typed <= job.clearance + ON_PLANE {
            assert!((start - typed).abs() < 1e-9 && arcs.iter().all(|m| (descent(m) - ramp).abs() < READ), "{row}: a start that was right stays: Z{start}, typed Z{typed}");
        } else {
            lowered += 1;
        }
    }
    let said: Vec<f64> = path.notes.iter().filter_map(|n| said_angle(n)).collect();
    if lowered > 0 {
        assert!(said.len() == 1 && (said[0] - flattest).abs() < 0.006, "{row}: {flattest} deg, {:?}", path.notes);
    } else {
        assert!(said.is_empty(), "{row}: {:?}", path.notes);
    }
    lowered
}

fn adaptive(clearance: f64, ramp: f64) -> PocketParams {
    PocketParams { bottom_z: -2.0, optimal_load: 0.45, strategy: PocketStrategy::Adaptive, retract_z: None, ..params(6.0, clearance, ramp, Link::Clearance) }
}

fn round(x: f64, r: f64) -> Loop {
    let pts = (0..128).map(|i| f64::from(i) * TAU / 128.0).map(|a| Point2::new(x + r * a.cos(), r * a.sin())).collect();
    Loop::new(pts).expect("loop")
}

fn plan_adaptive(p: &PocketParams, walls: &Region) -> Toolpath {
    adaptive_v2(p, AdaptiveMethod::Spiral, walls, &CornerRelief::default()).expect("plans")
}

/// One row of the table of the issue for V2 2D Adaptive.
fn adaptive_row(clearance: f64, ramp: f64, before: f64) {
    let row = format!("clearance {clearance} ramp {ramp}");
    let job = Job { top: 0.0, clearance, floors: &[-2.0] };
    let was = typed_start(1.5, ramp, &job, -2.0).max(clearance);
    assert!((was - before).abs() < 5e-5, "{row}: the row of the issue: {was}");
    let path = plan_adaptive(&adaptive(clearance, ramp), &wall());
    assert_eq!(judge(&row, &path, &job, ramp, 1.5), usize::from(before > clearance), "{row}");
}

#[test]
fn an_adaptive_at_clearance_0_3_and_ramp_3_stays_under_the_plane() {
    adaptive_row(0.3, 3.0, 0.4697);
}

#[test]
fn an_adaptive_at_clearance_0_3_and_ramp_10_stays_under_the_plane() {
    adaptive_row(0.3, 10.0, 0.4928);
}

#[test]
fn an_adaptive_at_clearance_1_and_ramp_3_keeps_its_helix() {
    adaptive_row(1.0, 3.0, 1.0);
}

#[test]
fn an_adaptive_at_clearance_1_and_ramp_10_stays_under_the_plane() {
    adaptive_row(1.0, 10.0, 1.3237);
}

/// Two outlines of two levels: each level has its own angle, so one of them
/// can keep the ramp angle, and the note says the flattest one.
#[test]
fn each_level_of_each_outline_of_an_adaptive_has_its_own_start() {
    let walls = Region::new(vec![round(-12.0, 8.0), round(12.0, 8.0)]).expect("region");
    let mut seen = Vec::new();
    for (clearance, ramp) in [(0.0, 3.0), (0.3, 10.0), (0.75, 3.0), (5.0, 10.0)] {
        let p = PocketParams { bottom_z: -4.0, ..adaptive(clearance, ramp) };
        let job = Job { top: 0.0, clearance, floors: &[-2.0, -4.0, -2.0, -4.0] };
        let path = plan_adaptive(&p, &walls);
        seen.push(judge(&format!("clearance {clearance} ramp {ramp}"), &path, &job, ramp, 1.5));
    }
    assert_eq!(seen, [4, 4, 0, 0], "the helices that were lowered");
}

/// A level that is right keeps the ramp angle beside one that is lowered.
#[test]
fn a_lowered_level_of_an_adaptive_leaves_the_other_level_alone() {
    let walls = Region::new(vec![round(0.0, 8.0)]).expect("region");
    let p = PocketParams { bottom_z: -4.0, ..adaptive(1.0, 10.0) };
    let job = Job { top: 0.0, clearance: 1.0, floors: &[-2.0, -4.0] };
    assert_eq!(judge("two levels", &plan_adaptive(&p, &walls), &job, 10.0, 1.5), 1);
}

fn slot(width: f64, clearance: f64) -> TrochoidParams {
    TrochoidParams {
        tool_diameter: 6.0,
        width,
        loop_width: None,
        step: 1.0,
        max_engagement: 90.0,
        ret: TrochoidReturn::Microlift { height: 0.2 },
        smoothing: 0.0,
        stock_to_leave: 0.0,
        clearance_z: clearance,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        return_feed: 1200.0,
        plunge_feed: 200.0,
        climb: true,
        stock_top: None,
    }
}

/// The radius of the helix of [`slot`]: 97 % of the half-band.
fn slot_helix(width: f64) -> f64 {
    0.97 * (0.5 * width - 3.0)
}

fn plan_slot(p: &TrochoidParams) -> Toolpath {
    trochoid_v2(Point2::new(5.0, 3.0), Point2::new(21.0, 15.0), p).expect("plans")
}

/// The rows of the table of the issue for the V2 Trochoidal Slot.
#[test]
fn a_trochoidal_slot_stays_under_the_plane() {
    let rows = [(9.0, 0.3, 0.3956), (12.0, 0.3, 0.3956), (9.0, 0.55, 0.6351), (12.0, 0.55, 0.8747), (9.0, 1.0, 1.0), (12.0, 1.0, 1.0)];
    std::thread::scope(|s| {
        for (width, clearance, before) in rows {
            s.spawn(move || {
                let row = format!("width {width} clearance {clearance}");
                let job = Job { top: 0.0, clearance, floors: &[-2.0] };
                let was = typed_start(slot_helix(width), 3.0, &job, -2.0).max(clearance);
                assert!((was - before).abs() < 5e-5, "{row}: the row of the issue: {was}");
                let lowered = judge(&row, &plan_slot(&slot(width, clearance)), &job, 3.0, slot_helix(width));
                assert_eq!(lowered, usize::from(before > clearance), "{row}");
            });
        }
    });
}

/// Stock over Top of Part: the helix starts over that stock, not in it, on
/// each of the three levels. At 1.85 only the first level is lowered.
#[test]
fn a_trochoidal_slot_under_raised_stock_starts_in_the_air_on_each_level() {
    for (clearance, lowered) in [(1.0, 3), (1.3, 3), (1.85, 1), (6.0, 0)] {
        let p = TrochoidParams { bottom_z: -3.0, stock_top: Some(1.0), ..slot(12.0, clearance) };
        let job = Job { top: 1.0, clearance, floors: &[0.0, -2.0, -3.0] };
        assert_eq!(judge(&format!("clearance {clearance}"), &plan_slot(&p), &job, 3.0, slot_helix(12.0)), lowered);
    }
}

#[test]
fn the_two_planners_say_the_ramp_angle_and_the_flattest_one() {
    let of = |notes: Vec<String>| notes.into_iter().filter(|n| said_angle(n).is_some()).collect::<Vec<_>>();
    let walls = Region::new(vec![round(0.0, 8.0)]).expect("region");
    let text = |ramp: &str, flat: &str| format!("the entry helix goes down at less than the ramp angle of {ramp} degrees, down to {flat} degrees: so it starts at or under the clearance plane");
    assert_eq!(of(plan_adaptive(&adaptive(1.0, 10.0), &walls).notes), [format!("V2 adaptive: {}", text("10.00", "7.55"))]);
    assert_eq!(of(plan_slot(&slot(12.0, 0.3)).notes), [format!("V2 trochoidal slot: {}", text("3.00", "2.88"))]);
}
