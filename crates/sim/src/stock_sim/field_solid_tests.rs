//! `field_solid`'s tests: one pose's distance at known points, and the
//! pin that saving `hypot` calls changed no bit of it.
//! Provenance: our own fixtures.

use super::*;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

#[test]
fn a_stationary_pose_reads_its_profile_exactly() {
    // from == to: the sweep is one pose, and the flat's box read
    // must say what the (rho, z) half-plane says.
    let ax = [0.0, 0.0, 1.0];
    let d = pose_dist(ax, p(0.0, 0.0, 0.0), p(0.0, 0.3, 1.0), &RevKind::Flat { r: 1.0, flank: 5.0 });
    assert!((d + 0.7).abs() < 1e-12, "inside a cylinder: min(1 - 0.3, 1, 4) deep: {d}");
    let e = pose_dist(ax, p(0.0, 0.0, 0.0), p(0.0, 0.0, -2.0), &RevKind::Flat { r: 1.0, flank: 5.0 });
    assert_eq!(e, 2.0, "below the disc face it is the vertical excess");
    // The 45-degree cone, a point on its flank line: distance 0.
    let f = pose_dist(ax, p(0.0, 0.0, 0.0), p(2.0, 0.0, 2.0), &RevKind::Taper { r: 4.0, cot: 1.0 });
    assert!(f.abs() < 1e-12, "on the flank: {f}");
    // Twist drill (45-degree half angle, cone height 3, shank to z 10).
    let drill = RevKind::Drill { r: 3.0, cot: 1.0, flank: 10.0 };
    assert!(pose_dist(ax, p(0.0, 0.0, 0.0), p(2.0, 0.0, 2.0), &drill).abs() < 1e-12, "on drill cone");
    assert!(pose_dist(ax, p(0.0, 0.0, 0.0), p(3.0, 0.0, 6.0), &drill).abs() < 1e-12, "on drill flute");
    assert!((pose_dist(ax, p(0.0, 0.0, 0.0), p(4.0, 0.0, 6.0), &drill) - 1.0).abs() < 1e-12, "outside flute");
    assert!((pose_dist(ax, p(0.0, 0.0, 0.0), p(0.0, 0.0, -2.0), &drill) - 2.0).abs() < 1e-12, "below tip");
    assert!(pose_dist(ax, p(0.0, 0.0, 0.0), p(2.5, 0.0, 6.0), &drill) < -0.49, "inside flute");
}

#[test]
fn the_parallelogram_distance_is_exact_inside_and_at_the_edges() {
    let (o, e1, e2) = (p(0.0, 0.0, 0.0), [4.0, 0.0, 0.0], [0.0, 0.0, 10.0]);
    assert!((dist_pt_para(p(2.0, 3.0, 5.0), o, e1, e2) - 3.0).abs() < 1e-12, "the face");
    assert!((dist_pt_para(p(7.0, 4.0, 5.0), o, e1, e2) - 5.0).abs() < 1e-12, "an edge");
    assert!((dist_pt_para(p(-3.0, 0.0, -4.0), o, e1, e2) - 5.0).abs() < 1e-12, "a corner");
    // Degenerate: e1 parallel to e2 is the long segment.
    let d = dist_pt_para(p(0.0, 2.0, 7.0), o, [0.0, 0.0, 1.0], e2);
    assert!((d - 2.0).abs() < 1e-12, "a plunge's core is a segment: {d}");
}

#[test]
fn a_tilted_pose_rotates_the_profile_with_the_axis() {
    // The same world point under a 45-degree lean: the profile
    // lives in the axis frame, so the radial excess grows.
    let lean = [std::f64::consts::FRAC_1_SQRT_2, 0.0, std::f64::consts::FRAC_1_SQRT_2];
    let d = pose_dist(lean, p(0.0, 0.0, 0.0), p(0.0, 0.0, 5.0), &RevKind::Flat { r: 1.0, flank: 10.0 });
    let rho = 5.0 * std::f64::consts::FRAC_1_SQRT_2; // 3.54 radial
    assert!((d - (rho - 1.0)).abs() < 1e-9, "{d}");
}

/// `pose_dist` as it stood before it saved `hypot` calls: each profile
/// by its plain formula.
fn plain_pose_dist(ax: [f64; 3], t: Point3, q: Point3, kind: &RevKind) -> f64 {
    let y = sub(q, t);
    let zl = dot(y, ax);
    let rho = (dot(y, y) - zl * zl).max(0.0).sqrt();
    match kind {
        RevKind::Flat { r, flank } => {
            let (e1, e2, e3) = (rho - r, -zl, zl - *flank);
            if e1.max(e2).max(e3) > 0.0 {
                e1.max(0.0).hypot(e2.max(0.0)).hypot(e3.max(0.0))
            } else {
                e1.max(e2).max(e3)
            }
        }
        RevKind::Taper { r, cot } => {
            let h = r * cot;
            let g1 = (rho * cot - zl) / (cot * cot + 1.0).sqrt();
            if g1 <= 0.0 && zl <= h {
                -g1.abs().min(h - zl)
            } else {
                let flank = dist_pt_seg2(rho, zl, 0.0, 0.0, *r, h);
                let top = dist_pt_seg2(rho, zl, 0.0, h, *r, h);
                flank.min(top).min(rho.hypot(zl - zl.clamp(0.0, h)))
            }
        }
        RevKind::Drill { r, cot, flank } => {
            let h = r * cot;
            let f = flank.max(h);
            let d_cone = (rho * h - zl * r) / r.hypot(h);
            if rho <= *r && zl <= f && d_cone <= 0.0 {
                return d_cone.max(rho - r).max(zl - f);
            }
            let l2 = r * r + h * h;
            let tc = if l2 > 0.0 { ((rho * r + zl * h) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let dist_cone = (rho - tc * r).hypot(zl - tc * h);
            dist_cone.min((rho - r).max(0.0).hypot(zl - zl.clamp(h, f)))
        }
        RevKind::Bull { r, corner, flank } => super::super::field_bull::bull_dist(rho, zl, *r, *corner, *flank),
        RevKind::Dove { r, cot, corner, flank } => super::super::field_dove::dove_dist(rho, zl, *r, *cot, *corner, *flank),
    }
}

/// The saved `hypot` calls change no bit: each profile, upright and
/// leaned, at points on, a few ulps beside and well off each of its
/// corners and faces.
#[test]
fn a_pose_reads_its_plain_formula_bit_for_bit() {
    let n = 1.0f64.hypot(0.3);
    let kinds = [
        RevKind::Flat { r: 3.0, flank: 20.0 },
        RevKind::Taper { r: 3.0, cot: 1.0 },
        RevKind::Taper { r: 3.0, cot: 9.5 },
        RevKind::Drill { r: 3.0, cot: 0.6, flank: 20.0 },
        RevKind::Bull { r: 3.0, corner: 1.0, flank: 20.0 },
        RevKind::Bull { r: 3.0, corner: 4.0, flank: 20.0 },
        RevKind::Dove { r: 3.0, cot: 0.5, corner: 0.4, flank: 4.0 },
    ];
    let near = |v: f64| [v, v.next_up(), v.next_down(), v + 1e-9, v - 1e-9, v + 0.07, v - 0.07];
    let rhos = [0.0, 1e-170, 1.0, 1.3, 2.0, 2.6, 3.0, 5.5].map(near);
    let zls = [0.0, 1e-170, 0.4, 1.0, 1.8, 2.0, 3.0, 4.0, 20.0, 28.5, -1.3].map(near);
    let t = p(0.5, -0.25, 7.0);
    let (mut inside, mut outside) = (0, 0);
    for kind in &kinds {
        for ax in [[0.0, 0.0, 1.0], [0.3 / n, 0.0, 1.0 / n]] {
            for rho in rhos.as_flattened() {
                for zl in zls.as_flattened() {
                    let q = add(add(t, scale(ax, *zl)), scale([ax[2], 0.0, -ax[0]], *rho));
                    let (got, want) = (pose_dist(ax, t, q, kind), plain_pose_dist(ax, t, q, kind));
                    assert_eq!(got.to_bits(), want.to_bits(), "rho {rho:e} zl {zl:e} axis {ax:?}: {got:e} vs {want:e}");
                    if want < 0.0 { inside += 1 } else { outside += 1 }
                }
            }
        }
    }
    assert!(inside > 5_000 && outside > 5_000, "both sides are asked for: {inside} inside, {outside} outside");
}
