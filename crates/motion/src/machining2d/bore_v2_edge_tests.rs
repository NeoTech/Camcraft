//! Unit tests of the V2 Bore (#4889) at the edges of its numbers: the smallest
//! holes, the angle and the pitch of the helix, the holes that were drilled
//! first, the clearance plane, and grids of plain sizes in millimetres and
//! inches.
//! Provenance: our own tests; the numbers are worked out in the plan of the issue.

use super::tests::{HELICAL, band, hole, params, plan, plan_in, with};
use super::*;

fn helical(d: f64, pitch: f64) -> BoreParams {
    with(HELICAL, |p| (p.holes[0].radius, p.stepdown) = (0.5 * d, pitch))
}

#[test]
fn the_smallest_hole_and_the_steepest_helix_are_planned_and_the_next_one_is_not() {
    assert!(plan(&helical(10.1, 0.08)).is_ok(), "0.05 mm of room");
    assert!(plan(&helical(10.08, 0.08)).expect_err("0.04 mm of room").contains("no room for a tool of 10.000 mm in 10.080 mm"));
    assert!(plan(&helical(10.0, 0.08)).is_err());
    // In 12 mm the helix has a radius of 1 mm: a pitch of 1 is 9.0 deg, of 2 is 17.7 deg.
    assert!(plan(&helical(12.0, 1.0)).is_ok() && plan(&helical(12.0, 1.683)).is_ok());
    let why = plan(&helical(12.0, 2.0)).expect_err("too steep");
    assert!(why.contains("needs a helix of 17.7 deg") && why.contains("to 1.683 mm or less"), "{why}");
    let short = |pitch: f64| plan_in(&helical(20.0, pitch), 20.0, |j| j.flute = Some(band("flute", 0.0, 2.0, 5.0)), 0.0);
    assert!(short(2.0).is_ok());
    assert!(short(2.01).expect_err("over the flute").contains("deeper than the flute (2.000 mm)"));
}

/// Ø30 with a tool of 10 mm needs 5.1 mm of radius open; a tool that does not cut at its centre needs its share.
#[test]
fn a_hole_that_was_drilled_first_takes_the_core_and_the_dead_centre() {
    let run = |p: &BoreParams, open: f64| plan_in(p, 20.0, |_| (), open);
    let wide = helical(30.0, 1.0);
    let why = run(&wide, 0.0).expect_err("a core");
    assert!(why.contains("a core of 10.000 mm would stay. Drill 10.200 mm or more"), "{why}");
    assert!(run(&wide, 5.09).is_err() && run(&wide, 5.1).is_ok());
    assert!(run(&helical(20.0, 1.0), 0.0).is_ok() && run(&helical(20.01, 1.0), 0.0).is_err(), "the tool reaches the axis and no further");
    let dead = |d: f64, open: f64| run(&BoreParams { links: Links { approach: crate::approach::Approach { center_cutting: false, ..params(HELICAL).links.approach }, ..params(HELICAL).links }, ..helical(d, 1.0) }, open);
    assert!(dead(15.0, 0.0).is_ok() && dead(14.9, 0.0).is_err(), "half the tool radius");
    let why = dead(12.0, 1.59).expect_err("a dead centre");
    assert!(why.contains("does not cut at its centre") && why.contains("Drill 3.200 mm or more"), "{why}");
    assert!(dead(12.0, 1.6).is_ok());
    // Rings: straight down only in a hole that is open for the whole tool where the first turn starts.
    let rings = with(BoreStrategy::Rings, |p| p.links.approach.center_cutting = false);
    let why = run(&rings, 6.0).expect_err("12 mm");
    assert!(why.contains("Set Entry to Helix. Drill 12.867 mm or more"), "{why}");
    assert!(run(&rings, 6.4335).is_ok());
    let helix = |d: f64| run(&BoreParams { entry: Entry3D::Helix, holes: vec![hole(0.0, 0.0, d, 20.0, 8.0, false)], ..rings.clone() }, 0.0);
    assert!(helix(15.4).is_ok(), "a helix of 2.5 mm fits beside the ring");
    assert!(helix(15.39).expect_err("too small").contains("no room to enter by a helix of 2.500 mm"));
}

/// The way off a level can cross the helix of the next level at one height: the shared crossing law reports it. The helix
/// stays inside the way off, or, for a tool that does not cut at its centre, takes another radius.
#[test]
fn a_helix_entry_crosses_no_way_off() {
    use crate::verify::verify_crossed_pairs;
    for (centre, from, to) in [(true, 102, 320), (false, 155, 320)] {
        for tenths in (from..=to).step_by(7) {
            for down in [1.2, 3.0, 4.5, 5.0] {
                let p = with(BoreStrategy::Rings, |p| {
                    (p.entry, p.stepdown, p.holes[0].radius, p.links.approach.center_cutting) = (Entry3D::Helix, down, 0.05 * f64::from(tenths), centre);
                });
                let path = plan(&p).unwrap_or_else(|e| panic!("{tenths} {down}: {e}"));
                assert_eq!(verify_crossed_pairs(&path, 0.01), Vec::<[usize; 2]>::new(), "D{} step {down}, cuts at its centre: {centre}", f64::from(tenths) / 10.0);
            }
        }
    }
}

/// A clearance plane just over the stock: the helix starts at it, a little less steep, and the path says so.
#[test]
fn a_low_clearance_plane_makes_the_pitch_smaller() {
    let low = with(HELICAL, |p| (p.clearance_z, p.stepdown, p.holes[0].through) = (20.3, 5.0, false));
    let path = plan(&low).unwrap_or_else(|e| panic!("{e}"));
    assert!(path.moves.iter().all(|m| m.from.z <= 20.3 && m.to.z <= 20.3));
    assert!(path.notes.iter().any(|n| n.contains("takes 4.511 mm a turn and not 5.000 mm")), "{:?}", path.notes);
    assert!(plan(&BoreParams { clearance_z: 40.0, ..low.clone() }).expect("planned").notes.iter().all(|n| !n.contains("a turn and not")));
    for over in [1e-3, 0.01, 0.1, 0.49, 0.5, 0.51, 1.0, 3.0] {
        for pitch in [0.1, 0.7, 1.0, 4.9] {
            let p = BoreParams { clearance_z: 20.0 + over, stepdown: pitch, ..low.clone() };
            assert!(plan(&p).is_ok(), "{over} {pitch}: {:?}", plan(&p).err());
        }
    }
}

#[test]
fn a_spring_pass_over_a_deep_hole_says_what_it_reaches() {
    let spring = |top: f64| plan_in(&with(BoreStrategy::Helical { spring_pass: true }, |p| p.holes[0].top_z = top), top, |_| (), 0.0).expect("planned").notes;
    assert!(spring(20.0).iter().all(|n| !n.contains("spring pass")));
    assert!(spring(30.0).iter().any(|n| n.contains("only the lowest 22.000 mm of the wall")), "{:?}", spring(30.0));
}

/// Plain sizes: pitch and stepdown, mouth and hole in steps of a tenth, and in parts of an inch. Only the angle and the
/// flute may refuse one.
#[test]
fn each_plain_size_is_planned() {
    let mut wrong: Vec<String> = Vec::new();
    let mut planned = 0;
    let mut one = |p: &BoreParams, what: String| {
        let raw = p.holes[0].top_z;
        let rc = p.holes[0].radius - 0.5 * p.tool_diameter;
        let steep = p.strategy != BoreStrategy::Rings && p.stepdown.atan2(std::f64::consts::TAU * rc).to_degrees() > 15.0;
        match plan_in(p, raw, |_| (), 0.0) {
            Ok(_) => planned += 1,
            Err(e) if steep && e.contains("steeper than 15 deg") => {}
            Err(e) => wrong.push(format!("{what}: {e}")),
        }
    };
    let tenth = |k: usize| k as f64 / 10.0;
    for (i, d) in (102..=200).step_by(7).enumerate() {
        for mouth in (50..=250).step_by(11) {
            for down in 1..=50 {
                if (down + mouth + i) % 3 == 0 {
                    let at = |p: &mut BoreParams| (p.holes[0].radius, p.holes[0].top_z, p.stepdown) = (0.5 * tenth(d), tenth(mouth), tenth(down));
                    one(&with(HELICAL, at), format!("helix D{} from {} pitch {}", tenth(d), tenth(mouth), tenth(down)));
                    if (down + mouth) % 5 == 0 {
                        one(&with(BoreStrategy::Rings, at), format!("rings D{} from {} step {}", tenth(d), tenth(mouth), tenth(down)));
                    }
                }
            }
        }
    }
    let inch = |k: usize| k as f64 * 25.4 / 64.0;
    for d in 25..=47 {
        for down in 1..=12 {
            let at = |p: &mut BoreParams| {
                (p.tool_diameter, p.stepdown, p.through_allowance, p.climb) = (inch(24), inch(down), inch(2), d % 2 == 0);
                p.holes = vec![hole(inch(3 * d + 1), -inch(d + 7), inch(d), inch(48), 0.0, true)];
            };
            one(&with(HELICAL, at), format!("helix {d}/64 in pitch {down}/64"));
            one(&with(BoreStrategy::Rings, at), format!("rings {d}/64 in step {down}/64"));
        }
    }
    assert!(wrong.is_empty() && planned > 3000, "{planned} planned, {} refused: {:?}", wrong.len(), wrong.iter().take(4).collect::<Vec<_>>());
}
