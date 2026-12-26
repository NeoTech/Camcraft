//! #8079: the tangent arc and the tangent line, by their own geometry.
//! The arc's lead-in starts `r` off the pass and `r` back along it,
//! moving in toward the pass, and meets the join moving along it; the
//! lead-out mirrors it. The line is one straight move along the tangent.
//! Where the plunge over a lead's start stands is the emitter's
//! (`rotary_flow_emit/lead_across_tests.rs`).

use super::*;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn dir(a: Point3, b: Point3) -> Point3 {
    let d = b - a;
    scale(d, 1.0 / d.dot(d).sqrt())
}

fn dist(a: Point3, b: Point3) -> f64 {
    (a - b).dot(a - b).sqrt()
}

/// The chord half-angle the arc's own budget allows.
fn half_step(radius: f64, tol: f64) -> f64 {
    (1.0 - tol / radius).acos()
}

const ARC: RotaryLead = RotaryLead::TangentArc { radius: 2.0 };

#[test]
fn the_tangent_arc_lead_in_starts_r_off_and_r_back_moving_in_and_meets_the_pass_along_it() {
    // A pass at radius 9 travelling +Y, the station radial +X.
    let join = p3(9.0, 0.0, 2.0);
    let tol = 0.01;
    let pts = points(ARC, join, p3(0.0, 0.7, 0.0), [1.0, 0.0, 0.0], tol, true).unwrap();
    // The first move of the lead: from 2 mm off the pass and 2 mm back
    // along it (the plunge's end), moving radially in.
    assert!(dist(pts[0], p3(11.0, -2.0, 2.0)) < 1e-12, "the arc starts r off and r back: {:?}", pts[0]);
    let first = dir(pts[0], pts[1]);
    assert!(first.dot(p3(-1.0, 0.0, 0.0)) > half_step(2.0, tol).cos() - 1e-9, "the first move runs in toward the pass: {first:?}");
    assert_eq!(*pts.last().unwrap(), join, "the lead-in ends ON the pass start, bit for bit");
    let n = pts.len();
    let last = dir(pts[n - 2], pts[n - 1]);
    assert!(last.dot(p3(0.0, 1.0, 0.0)).clamp(-1.0, 1.0).acos() <= half_step(2.0, tol) + 1e-9, "the arc meets the pass along it: {last:?}");
    // A quarter turn: every point on the circle of radius 2 about the
    // centre r out over the join, in the plane of the tangent and radial.
    let centre = p3(11.0, 0.0, 2.0);
    assert!(pts.iter().all(|&q| (dist(q, centre) - 2.0).abs() < 1e-12 && (q.z - 2.0).abs() < 1e-12));
    assert!(pts.iter().all(|q| q.x >= 9.0 - 1e-12 && q.y <= 1e-12), "the arc stays on its quarter: {pts:?}");
    assert!(n >= 3, "the quarter is chorded: {n} points");
}

#[test]
fn the_tangent_arc_lead_out_leaves_along_the_pass_and_turns_out_the_mirror_of_the_in() {
    let join = p3(0.0, 9.0, -1.0);
    let t = p3(-1.0, 0.0, 0.0);
    let (radius, tol) = (1.5, 0.005);
    let lead = RotaryLead::TangentArc { radius };
    let pts = points(lead, join, t, [0.0, 1.0, 0.0], tol, false).unwrap();
    assert!(dir(join, pts[0]).dot(t).clamp(-1.0, 1.0).acos() <= half_step(radius, tol) + 1e-9, "{:?}", pts[0]);
    let end = *pts.last().unwrap();
    assert!(dist(end, p3(-1.5, 10.5, -1.0)) < 1e-12, "the lead-out ends r on and r out: {end:?}");
    let n = pts.len();
    assert!(dir(pts[n - 2], end).dot(p3(0.0, 1.0, 0.0)) > half_step(radius, tol).cos() - 1e-9, "the last move runs out");
    // The mirror: the lead-in onto a pass arriving along -t at the same
    // join walks the same points backwards.
    let back = points(lead, join, scale(t, -1.0), [0.0, 1.0, 0.0], tol, true).unwrap();
    for (a, b) in pts.iter().rev().skip(1).zip(back.iter().skip(1)) {
        assert!(dist(*a, *b) < 1e-9, "{a:?} vs {b:?}");
    }
}

#[test]
fn the_tangent_line_is_one_straight_move_along_the_tangent() {
    let join = p3(9.0, 0.0, 2.0);
    let lead = RotaryLead::TangentLine { length: 3.0 };
    let pts = points(lead, join, p3(0.0, 2.0, 0.0), [1.0, 0.0, 0.0], 0.01, true).unwrap();
    assert_eq!(pts, vec![p3(9.0, -3.0, 2.0), join], "the lead-in: the plunge's end, then one line onto the join");
    let out = points(lead, join, p3(0.0, 2.0, 0.0), [1.0, 0.0, 0.0], 0.01, false).unwrap();
    assert_eq!(out, vec![p3(9.0, 3.0, 2.0)], "the lead-out: one line on past the join");
}

#[test]
fn the_half_circle_is_the_shape_it_was() {
    let join = p3(9.0, 0.0, 2.0);
    let old = half_circle(join, p3(0.0, 0.7, 0.0), [1.0, 0.0, 0.0], 2.0, 0.01, true).unwrap();
    let new = points(RotaryLead::Tangential { radius: 2.0 }, join, p3(0.0, 0.7, 0.0), [1.0, 0.0, 0.0], 0.01, true).unwrap();
    assert_eq!(old, new);
    assert!(points(RotaryLead::None, join, p3(0.0, 1.0, 0.0), [1.0, 0.0, 0.0], 0.01, true).is_err());
}

#[test]
fn the_door_reads_each_shape_and_the_posed_kinds_take_the_half_circle_only() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let e = RotaryLead::TangentArc { radius: bad }.validate("Rotary Flow").unwrap_err().to_string();
        assert!(e.contains("tangent arc lead radius"), "{bad}: {e}");
        let e = RotaryLead::TangentLine { length: bad }.validate("Rotary Guided").unwrap_err().to_string();
        assert!(e.contains("tangent line lead length") && e.contains("set a length"), "{bad}: {e}");
    }
    assert!(ARC.validate("Rotary Flow").is_ok());
    assert!(RotaryLead::TangentLine { length: 4.0 }.validate("Rotary Flow").is_ok());
    for lead in [ARC, RotaryLead::TangentLine { length: 4.0 }] {
        let e = lead.validate_posed("Rotary Parallel").unwrap_err().to_string();
        assert!(e.contains("Rotary Parallel") && e.contains("pick Half circle"), "{e}");
    }
    assert!(RotaryLead::Tangential { radius: 1.0 }.validate_posed("Rotary Contour").is_ok());
    assert!(RotaryLead::None.validate_posed("Rotary Contour").is_ok());
    assert_eq!((ARC.size(), RotaryLead::TangentLine { length: 4.0 }.size(), RotaryLead::None.size()), (Some(2.0), Some(4.0), None));
}
