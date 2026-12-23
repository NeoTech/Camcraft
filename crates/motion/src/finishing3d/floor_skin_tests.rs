//! #8355: the skin under the programmed floor, at the kernel: its size, the
//! height that level ground is held at, and each reader of the floor law.
//! Provenance: our own hand-made facets.

use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

use super::crease::shrink;
use super::edge::fold_best;
use super::floor_skin::{held, level, lift};
use super::params::{Finish3DParams, FinishPattern, GapLink};
use super::support::{build_sups, support_at, support_grad};

const R: f64 = 3.0;
/// The floor of the issue as a binary STL stores it, and the Bottom Z that
/// the stock's top gives.
const GROUND: f64 = 16.219_999_313_354_492;
const BOTTOM: f64 = 16.219_999_618_530_27;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn quad(a: Point3, b: Point3, c: Point3, d: Point3) -> Vec<Triangle> {
    vec![Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// A sheet over x and y in 0..30 whose height is `z(x)` at x = 0, 15, 30.
fn sheet(z: [f64; 3]) -> Vec<Triangle> {
    let mut f = quad(p(0.0, 0.0, z[0]), p(15.0, 0.0, z[1]), p(15.0, 30.0, z[1]), p(0.0, 30.0, z[0]));
    f.extend(quad(p(15.0, 0.0, z[1]), p(30.0, 0.0, z[2]), p(30.0, 30.0, z[2]), p(15.0, 30.0, z[1])));
    f
}

#[test]
fn the_skin_grows_with_the_model_between_its_limits() {
    let skin = |s: f64| build_sups(&[Triangle::new(p(0.0, 0.0, 0.0), p(s, 0.0, 0.0), p(0.0, s, 0.0))], R).skin();
    assert_eq!(skin(1.0), 1e-5, "a small model keeps the least skin");
    assert_eq!(skin(300.0), 4.0 * f64::from(f32::EPSILON) * 300.0);
    assert_eq!(skin(1e6), 1e-3, "never past a micron");
    // An origin at the part's middle halves its coordinates, not the skin.
    let mid = [Triangle::new(p(-150.0, 0.0, 0.0), p(150.0, 0.0, 0.0), p(0.0, 1.0, 0.0))];
    assert_eq!(build_sups(&mid, R).skin(), skin(300.0));
    // A small face far up in Z: the file's step follows its height, not its size.
    let high = [Triangle::new(p(0.0, 0.0, 500.0), p(1.0, 0.0, 500.0), p(0.0, 1.0, 500.0))];
    assert_eq!(build_sups(&high, R).skin(), skin(500.0));
    // Four whole steps of the 32-bit number at any reach, so a floor and a
    // Bottom Z that are each rounded on their own always meet.
    for reach in [20.0f32, 127.9, 128.1, 511.0, 1000.0] {
        let step = f64::from(f32::from_bits(reach.to_bits() + 1)) - f64::from(reach);
        assert!(skin(f64::from(reach)) >= 4.0 * step, "{reach}: {} against a step of {step}", skin(f64::from(reach)));
    }
}

#[test]
fn ground_is_held_at_the_floor_only_between_the_float_skin_and_the_32_bit_skin() {
    let at = |under: f64| held(BOTTOM - under + R, R, BOTTOM, 1e-5);
    assert_eq!(at(3.05e-7), Some(BOTTOM + R));
    assert_eq!(at(9.9e-6), Some(BOTTOM + R));
    assert_eq!(at(1.01e-5), None, "under the skin: dropped");
    assert_eq!(at(0.5e-7), None, "inside the float skin: the exact answer stands");
    assert_eq!(at(-1.0), None);
    let up = p(0.0, 0.0, 1.0);
    assert!(level(up) && !level(p(0.0011, 0.0, 1.0)) && !level(p(0.0, 0.0, -1.0)));
    let c = p(1.0, 2.0, GROUND + R);
    assert_eq!(lift(c, up, R, BOTTOM, 1e-5), p(1.0, 2.0, BOTTOM + R));
    assert_eq!(lift(c, p(0.6, 0.0, 0.8), R, BOTTOM, 1e-5), c, "a slope is not lifted");
}

#[test]
fn the_support_and_its_gradient_hold_a_level_floor_at_bottom_z() {
    let sups = build_sups(&sheet([GROUND; 3]), R);
    assert_eq!(support_at(7.0, 11.0, R, BOTTOM, &sups), Some(BOTTOM + R));
    let q = Point2::new(7.0, 11.0);
    assert_eq!(support_grad(q, Point2::new(1.0, 0.0), R, BOTTOM, &sups), Some((BOTTOM + R, 0.0)));
    // One skin deeper is dropped as ever; at the floor it answers itself.
    assert_eq!(support_at(7.0, 11.0, R, GROUND + 2.0 * sups.skin(), &sups), None);
    assert_eq!(support_grad(q, Point2::new(1.0, 0.0), R, GROUND + 2.0 * sups.skin(), &sups), None);
    assert_eq!(support_at(7.0, 11.0, R, GROUND, &sups), Some(GROUND + R));
}

#[test]
fn a_slope_keeps_the_exact_floor() {
    // A 1 in 10 slope: the foot under the floor is dropped, skin or not.
    let sups = build_sups(&sheet([BOTTOM - 1.5, BOTTOM, BOTTOM + 1.5]), R);
    let lift = R * (1.01f64.sqrt() - 1.0); // a ball on the slope stands its tip this much over the foot
    let x = |over: f64| 15.0 + (over - lift) / 0.1; // where the tip is `over` Bottom Z
    assert!(support_at(x(3e-6), 11.0, R, BOTTOM, &sups).is_some_and(|z| z - R < BOTTOM + 4e-6));
    assert_eq!(support_at(x(-3e-6), 11.0, R, BOTTOM, &sups), None);
}

#[test]
fn an_exact_answer_wins_over_a_held_one() {
    // Two level sheets, one inside the float skin and one a 32-bit hair
    // lower: the first one's own height is kept to the bit.
    let near = BOTTOM - 0.5e-7;
    let mut f = sheet([GROUND; 3]);
    f.extend(sheet([near; 3]));
    let sups = build_sups(&f, R);
    assert_eq!(support_at(7.0, 11.0, R, BOTTOM, &sups), Some(near + R));
    assert_eq!(support_grad(Point2::new(7.0, 11.0), Point2::new(1.0, 0.0), R, BOTTOM, &sups).map(|g| g.0), Some(near + R));
}

#[test]
fn a_held_centre_must_be_clear() {
    // A wall beside the floor: the ball that would bite it is not held.
    let mut f = sheet([GROUND; 3]);
    f.extend(quad(p(9.0, 0.0, 0.0), p(9.0, 30.0, 0.0), p(9.0, 30.0, 30.0), p(9.0, 0.0, 30.0)));
    let sups = build_sups(&f, R);
    assert_eq!(support_at(7.0, 11.0, R, BOTTOM, &sups), None);
    assert_eq!(support_at(5.9, 11.0, R, BOTTOM, &sups), Some(BOTTOM + R));
}

#[test]
fn a_fold_between_level_facets_is_held_at_the_floor() {
    // Two facets that lean by 9 in 10 000 to each side of a ridge: the
    // ball over the ridge rests on the edge alone.
    let lean = 15.0 * 9e-4;
    let sups = build_sups(&sheet([GROUND - lean, GROUND, GROUND - lean]), R);
    let ray = (1.0, 0.0);
    assert_eq!(fold_best(&sups, 15.0, 11.0, R, BOTTOM, ray, None), Some((BOTTOM + R, 0.0)));
    assert_eq!(support_at(15.0, 11.0, R, BOTTOM, &sups), Some(BOTTOM + R));
    // A wall 2 mm from the ridge: the held ball would bite it.
    let mut walled = sheet([GROUND - lean, GROUND, GROUND - lean]);
    walled.extend(quad(p(17.0, 0.0, 0.0), p(17.0, 30.0, 0.0), p(17.0, 30.0, 30.0), p(17.0, 0.0, 30.0)));
    assert_eq!(fold_best(&build_sups(&walled, R), 15.0, 11.0, R, BOTTOM, ray, None), None);
    // An answer above keeps its place, and a sloped fold the exact floor.
    assert_eq!(fold_best(&sups, 15.0, 11.0, R, BOTTOM, ray, Some(BOTTOM + R)), None);
    let steep = build_sups(&sheet([GROUND - 1.0, GROUND, GROUND - 1.0]), R);
    assert_eq!(fold_best(&steep, 15.0, 11.0, R, BOTTOM, ray, None), None);
    assert!(fold_best(&steep, 15.0, 11.0, R, GROUND, ray, None).is_some());
}

/// The kept stretch of the corner along x between a floor at `z` and the
/// face through its edge at y = 0 with the unit normal `n` (in y and z).
fn corner_kept(z: f64, floor: Point3, n: Point3) -> Option<(Point3, Point3)> {
    // A face of 20 mm from the edge, up its own slope.
    let up = |m: Point3, side: f64| p(0.0, side * m.z * 20.0, -side * m.y * 20.0);
    let face = |m: Point3, side: f64| {
        let u = up(m, side);
        quad(p(0.0, 0.0, z), p(30.0, 0.0, z), p(30.0, u.y, z + u.z), p(0.0, u.y, z + u.z))
    };
    let mut f = face(floor, 1.0);
    f.extend(face(n, -1.0));
    let sum = p(0.0, floor.y + n.y, floor.z + n.z);
    let k = 2.0 * R / sum.dot(sum);
    let c = |x: f64| p(x, sum.y * k, z + sum.z * k);
    let op = Finish3DParams {
        pattern: FinishPattern::Pencil,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance: 0.02,
        chord_tolerance: None,
        clearance_z: 60.0,
        retract_z: None,
        gap_link: GapLink::Jump,
        top_z: 50.0,
        bottom_z: BOTTOM,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    };
    shrink(c(5.0), c(25.0), floor, n, &op, R, &build_sups(&f, R))
}

#[test]
fn a_corner_on_a_level_floor_is_lifted_to_bottom_z_where_the_lifted_ball_is_clear() {
    let (up, wall) = (p(0.0, 0.0, 1.0), p(0.0, 1.0, 0.0));
    let z = |k: Option<(Point3, Point3)>| k.map(|(a, b)| (a.z, b.z));
    assert_eq!(z(corner_kept(GROUND, up, wall)), Some((BOTTOM + R, BOTTOM + R)));
    assert_eq!(z(corner_kept(BOTTOM - 2e-5, up, wall)), None, "under the skin");
    assert_eq!(z(corner_kept(BOTTOM + 1.0, up, wall)), Some((BOTTOM + 1.0 + R, BOTTOM + 1.0 + R)));
    // A wall that leans over the floor: 9e-6 up is a bite in it.
    let over = p(0.0, 0.8, -0.6);
    assert!(corner_kept(BOTTOM, up, over).is_some());
    assert_eq!(corner_kept(BOTTOM - 9e-6, up, over), None);
    // No level face: the exact floor stands (the tip rides over the root).
    let (a, b) = (p(0.0, -0.6, 0.8), p(0.0, 0.6, 0.8));
    let over_root = R * (1.0 / 0.8 - 1.0);
    assert!(corner_kept(BOTTOM - over_root, a, b).is_some());
    assert_eq!(corner_kept(BOTTOM - over_root - 3e-6, a, b), None);
}
