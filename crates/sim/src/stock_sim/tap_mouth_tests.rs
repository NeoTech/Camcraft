//! #10093: the lead-in at the mouth of a tapped hole, and the shoulders beside
//! it, on synthetic M8 x 1.25 holes (ISO 724: D1 6.647). Our own fixtures.

use super::*;
use crate::stock_sim::tap_bore::other_wall;

#[path = "tap_mouth_jobs_tests.rs"]
mod jobs;
#[path = "tap_mouth_faces_tests.rs"]
mod faces;

/// The mouth of the wall at D1, and its foot.
const MOUTH: f64 = 10.0;
const FOOT: f64 = 0.0;
const D1: f64 = 3.3235;
const PITCH: f64 = 1.25;
/// Half of TD1 (6H at 1.25 mm pitch: 0.265).
const HALF_BAND: f64 = 0.1325;
const TOL: f64 = 0.01;
const WALL: ThreadWall = ThreadWall { r: D1, fit: 0.02, pitch: PITCH, thread: [FOOT, f64::INFINITY], major: 4.0 };

/// The walls that follow `profile`, (r, z) pairs from the foot up, over the
/// part of the circle from 0 to `sides` of 96 flats.
fn turned(profile: &[(f64, f64)], sides: usize) -> Vec<Triangle> {
    let p = |(r, z): (f64, f64), k: usize| {
        let a = std::f64::consts::TAU * (k % 96) as f64 / 96.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let quad = |k: usize, w: &[(f64, f64)]| {
        let (a, b, c, d) = (p(w[0], k), p(w[0], k + 1), p(w[1], k + 1), p(w[1], k));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    (0..sides).flat_map(|k| profile.windows(2).flat_map(move |w| quad(k, w))).collect()
}

/// A hole at D1 whose mouth goes on over `above`, (r, height) pairs.
fn hole(above: &[(f64, f64)]) -> Vec<Triangle> {
    let line: Vec<(f64, f64)> = [(D1, -MOUTH), (D1, 0.0)].iter().chain(above).map(|(r, z)| (*r, z + MOUTH)).collect();
    turned(&line, 96)
}

/// The front of a block on one side, from `z0` to `z1`: a flat wall at `near`
/// from the axis with the draft `lean` (mm for each mm of height).
fn front(near: f64, half: f64, z0: f64, z1: f64, lean: f64) -> Vec<Triangle> {
    let p = |y: f64, z: f64| Point3::new(near + (z - z0) * lean, y, z);
    let (a, b, c, d) = (p(-half, z0), p(half, z0), p(half, z1), p(-half, z1));
    vec![Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

fn refused(bodies: &[&[Triangle]], drill: f64) -> bool {
    other_wall(bodies, [0.0, 0.0], &[WALL], [drill - HALF_BAND - TOL, drill - TOL], FOOT)
}

/// A cone from D1 that opens by `degrees`, `height` high.
fn cone(degrees: f64, height: f64) -> (f64, f64) {
    (D1 + height * degrees.to_radians().tan(), height)
}

/// A fillet of `radius` at the mouth, drawn with `chords`.
fn fillet(radius: f64, chords: u32) -> Vec<(f64, f64)> {
    (1..=chords)
        .map(|k| std::f64::consts::FRAC_PI_2 * f64::from(k) / f64::from(chords))
        .map(|a| (D1 + radius * (1.0 - a.cos()), radius * a.sin()))
        .collect()
}

#[test]
fn a_lead_in_that_starts_at_the_mouth_and_goes_round_is_part_of_the_hole() {
    let two = vec![cone(2.0, 0.6), (cone(2.0, 0.6).0 + 0.6 * 2.6_f64.to_radians().tan(), 1.2)];
    for above in [vec![cone(1.5, 1.0)], vec![cone(2.0, 1.25)], vec![cone(2.5, 1.0)], vec![cone(2.8, 1.2)], two, fillet(1.0, 24), fillet(6.0, 18)] {
        for drill in [3.4, 3.45] {
            assert!(!refused(&[&hole(&above)], drill), "drill {drill}, {above:?}");
        }
    }
    // The 6.9 drill cuts a fillet of 8 mm higher than one pitch over the mouth.
    assert!(!refused(&[&hole(&fillet(8.0, 18))], 3.4) && refused(&[&hole(&fillet(8.0, 18))], 3.45));
}

#[test]
fn a_shoulder_on_one_side_is_refused_with_each_draft() {
    // It starts at D1, as a lead-in does. The jobs of review 6567586921.
    for degrees in [0.0_f64, 0.5, 1.5, 2.0, 2.4, 2.8] {
        let mut part = hole(&[]);
        part.extend(front(D1, 3.0, MOUTH, MOUTH + 1.2, degrees.to_radians().tan()));
        assert!(refused(&[&part], 3.45), "a flat front with a draft of {degrees}");
        // The same as a piece of a cone, up to all but one of its flats.
        for sides in [8, 48, 95].into_iter().filter(|_| degrees >= 1.5) {
            let mut part = hole(&[]);
            let (r, z) = cone(degrees, 1.2);
            part.extend(turned(&[(D1, MOUTH), (r, MOUTH + z)], sides));
            assert!(refused(&[&part], 3.45), "{sides} of 96 flats, {degrees} degrees");
        }
    }
    // A shoulder beside a right lead-in, and one in the middle of it.
    for near in [3.31, 3.33, 3.40] {
        let mut part = hole(&fillet(8.0, 18));
        part.extend(front(near, 3.0, MOUTH - 1.0, MOUTH + 8.0, 0.0));
        assert!(refused(&[&part], 3.45) && refused(&[&part], 3.42), "a shoulder at {near} beside a fillet");
    }
}

#[test]
fn a_lead_in_that_is_not_about_the_axis_is_refused() {
    // The top of the cone stands 0.02 to one side.
    let mut part = hole(&[]);
    let shift = |p: Point3| if p.z > MOUTH + 0.5 { Point3::new(p.x + 0.02, p.y, p.z) } else { p };
    let top = cone(2.0, 1.2);
    part.extend(turned(&[(D1, MOUTH), (top.0, MOUTH + top.1)], 96).iter().map(|t| Triangle::new(shift(t.a), shift(t.b), shift(t.c))));
    assert!(refused(&[&part], 3.45));
}

#[test]
fn a_bore_of_another_size_over_a_short_cone_is_no_lead_in() {
    for (draft, high) in [(0.01_f64, 0.8), (0.03, 0.8), (0.25, 0.8), (0.01, 1.2), (0.25, 1.2), (0.25, 0.4)] {
        for end in [1.24, 9.0] {
            let bore = 3.36 + (end - high) * draft.to_radians().tan();
            assert!(refused(&[&hole(&[(3.36, high), (bore, end)])], 3.45), "draft {draft} over a cone of {high}, to {end}");
        }
    }
}

#[test]
fn a_cone_that_does_not_start_at_the_mouth_is_no_lead_in() {
    // Over a groove at the mouth, at D1 again; and over a step at the mouth.
    let lip = [hole(&[]), turned(&[(D1, MOUTH + 0.4), (cone(2.0, 0.8).0, MOUTH + 1.2)], 96)].concat();
    assert!(refused(&[&lip], 3.45));
    assert!(refused(&[&hole(&[(3.36, 0.0), (3.36 + cone(2.0, 1.2).0 - D1, 1.2)])], 3.45));
}

#[test]
fn a_lead_in_ends_one_pitch_over_the_mouth() {
    // One cone of 0.5 degrees: inside the drill for longer than one pitch.
    assert!(!refused(&[&hole(&[cone(0.5, PITCH)])], 3.45));
    assert!(refused(&[&hole(&[cone(0.5, 4.0)])], 3.45));
    // One that has left the drill at that height can go on.
    assert!(!refused(&[&hole(&[cone(2.8, 6.0)])], 3.38));
}

#[test]
fn a_shoulder_has_no_lower_limit() {
    // 3.310 and 3.315 are under the reach of a 6.9 drill, 3.26 of a 6.8 drill.
    for (near, drill, held) in [(3.31, 3.45, true), (3.315, 3.45, true), (3.328, 3.45, true), (3.26, 3.4, true), (3.0, 3.45, true), (3.46, 3.45, false)] {
        for half in [0.5, 3.0] {
            let mut part = hole(&[]);
            part.extend(front(near, half, MOUTH - 1.0, MOUTH + 0.5, 0.0));
            assert_eq!(refused(&[&part], drill), held, "a wall at {near}, {half} to each side, drill {drill}");
        }
    }
}

#[test]
fn one_more_body_never_frees_a_shoulder() {
    let (part, block) = (hole(&[]), front(3.361, 3.0, MOUTH - 1.0, MOUTH + 0.5, 0.0));
    let plate = turned(&[(D1, MOUTH + 1.0), (D1, MOUTH + 5.0)], 96);
    let both = [part.clone(), block.clone()].concat();
    for bodies in [vec![&both, &plate], vec![&plate, &both], vec![&part, &block], vec![&block, &part, &plate], vec![&plate, &block, &part]] {
        let bodies: Vec<&[Triangle]> = bodies.into_iter().map(Vec::as_slice).collect();
        assert!(refused(&bodies, 3.45));
    }
    // Two plates with holes at D1, and a room between them, have no shoulder.
    let over = turned(&[(D1 + 0.4, MOUTH), (D1 + 0.4, MOUTH + 2.0), (D1, MOUTH + 2.0), (D1, MOUTH + 5.0)], 96);
    assert!(!refused(&[&part, &plate], 3.45) && !refused(&[&part, &over], 3.45));
    // With no mouth in a body there is no shoulder either.
    assert!(!refused(&[&block], 3.45));
}

#[test]
fn a_lead_in_never_hides_a_second_wall_that_the_drill_cuts() {
    // Each wall is one that no test reads in a hole without a lead-in: under
    // the mouth, with corners at D1, or with a lean of more than 3 degrees.
    let lead = hole(&[cone(2.0, 1.2)]);
    let low = front(3.30, 3.0, MOUTH - 6.0, MOUTH - 2.0, 0.0);
    let narrow = front(3.30, 0.4, MOUTH - 1.0, MOUTH + 0.3, 0.0);
    let leaning = front(D1, 3.0, MOUTH, MOUTH + 1.2, 0.1);
    assert!(!refused(&[&lead], 3.45));
    for wall in [low, narrow, leaning] {
        assert!(!refused(&[&[hole(&[]), wall.clone()].concat()], 3.45), "it posts as on main");
        assert!(refused(&[&[lead.clone(), wall.clone()].concat()], 3.45) && refused(&[&lead, &wall], 3.45));
    }
    // The floor of a blind hole, as the point of a drill leaves it, is no wall.
    let floor = turned(&[(0.0, FOOT - 2.0), (D1, FOOT)], 96);
    assert!(!other_wall(&[&[lead, floor].concat()], [0.0, 0.0], &[WALL], [3.45 - HALF_BAND - TOL, 3.45 - TOL], FOOT - 2.0));
}

/// A face over 6 mm of Y through `a` and `b`, (x, z) pairs.
fn leaning(a: (f64, f64), b: (f64, f64)) -> Vec<Triangle> {
    let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    vec![Triangle::new(p(a, -3.0), p(a, 3.0), p(b, 3.0)), Triangle::new(p(a, -3.0), p(b, 3.0), p(b, -3.0))]
}

#[test]
fn a_leaning_face_is_a_floor_only_at_the_foot_of_the_wall_of_its_own_body() {
    let lead = hole(&[cone(2.0, 1.2)]);
    let both = |more: &[Triangle]| [refused_to(&[&[&lead, more].concat()]), refused_to(&[&lead, more])];
    // The point of a drill, and the chamfer at the open end of a hole.
    let point = turned(&[(0.0, FOOT - 2.0), (D1, FOOT)], 96);
    let chamfer = turned(&[(D1 + 0.5, FOOT - 0.5), (D1, FOOT)], 96);
    assert_eq!(both(&point), [false, true], "the point: a floor of its own body only");
    assert_eq!(both(&chamfer), [false, true], "the chamfer: of its own body only");
    // A collar with its own wall at D1 has its own floor.
    let collar = |low: (f64, f64), sides: usize| [turned(&[(D1, FOOT - 0.5), (D1, FOOT)], sides), turned(&[low, (D1, FOOT - 0.5)], sides)].concat();
    assert_eq!(both(&collar((D1 + 0.5, FOOT - 1.0), 96)), [false, false]);
    // A cone that goes in over the point of the drill; a collar on one side.
    let high = [turned(&[(0.5, FOOT - 1.5), (D1, FOOT + 0.5)], 96), turned(&[(D1, FOOT + 0.5), (D1, FOOT + 1.0)], 96)].concat();
    assert!(refused_to(&[&lead, &high]) && refused_to(&[&lead, &collar((D1 + 0.5, FOOT - 1.0), 80)]));
    // A flange over it with its own hole at D1, round the axis, is threaded
    // too, as with no lead-in. One that stands inside the fit is cut.
    let flange = |r: f64| turned(&[(9.0, MOUTH + 2.0), (r, MOUTH + 2.0), (r, MOUTH + 2.1), (9.0, MOUTH + 2.1)], 96);
    assert_eq!(refused_to(&[&lead, &flange(D1)]), refused_to(&[&hole(&[]), &flange(D1)]));
    assert!(!refused_to(&[&lead, &flange(D1)]) && refused_to(&[&lead, &flange(D1 - 0.03)]) && refused_to(&[&lead, &flange(D1 + 0.03)]));
    // A ridge: under the foot, at the foot, and beside the wall.
    let ridge = |z: f64, near: f64| [leaning((near, z), (near + 0.6, z - 0.6)), leaning((near, z), (near + 0.6, z + 0.6))].concat();
    for z in [FOOT - 1.0, FOOT - 0.3, FOOT + 3.0, MOUTH + 2.0] {
        assert_eq!(both(&ridge(z, 3.36)), [true, true], "a ridge at {z}");
    }
    let at_foot = turned(&[(D1, FOOT), (3.27, FOOT - 0.05), (3.9, FOOT - 0.7)], 96);
    assert_eq!(both(&at_foot), [true, true], "a face that starts at the foot and turns back");
    // Lean 0.5 to 0.7, with the toe down and with the nose up.
    for lean in [0.5_f64, 0.59, 0.61, 0.7, 0.95] {
        let out = lean / (1.0 - lean * lean).sqrt();
        for rise in [1.0, -1.0] {
            let face = leaning((3.40, FOOT - 1.0 + rise), (3.40 + out, FOOT - 1.0));
            assert_eq!(both(&face), [true, true], "lean {lean}, rise {rise}");
        }
    }
    // A face whose edges are all out of the drill: only its middle is in it.
    let p = Point3::new;
    let across = [Triangle::new(p(-9.0, -6.0, FOOT + 1.0), p(9.0, -6.0, FOOT + 4.0), p(0.0, 12.0, FOOT + 3.0))];
    assert_eq!(both(&across), [true, true], "a face that the axis goes through");
}

/// [`refused`] by the 6.9 drill, with its tip 2 mm under the foot.
fn refused_to(bodies: &[&[Triangle]]) -> bool {
    other_wall(bodies, [0.0, 0.0], &[WALL], [3.45 - HALF_BAND - TOL, 3.45 - TOL], FOOT - 2.0)
}
