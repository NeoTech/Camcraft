//! The swept-ball guard of the Rotary Flow kernel (#2824, review of
//! PR #3630): safe stations do not prove a safe cut. Each emitted move
//! carries the ball center along a segment, and the guard proves that
//! segment clear of every facet by the EXACT segment-to-triangle
//! distance - the point, edge and face reduction of Ericson, "Real-Time
//! Collision Detection" 5.1 (the sim's `dist_seg_tri` law, written for
//! this crate, which does not depend on the sim).
//!
//! A posed move also turns its tool axis. The controller interpolates
//! the tip and the axis; the ball center then leaves the straight
//! segment by at most `r * (1 - cos(theta / 2))`, where `theta` is the
//! angle between the two poses (the normalized blend of two unit
//! vectors has the length `cos` of half the angle at its worst). The
//! guard adds that bound to the clearance that it demands, so the
//! proof covers the interpolated sweep too.
//!
//! Provenance: closest-point queries between convex primitives from
//! Ericson (2005), chapter 5; the interpolated-axis bound is elementary
//! vector geometry. No vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::finishing3d::seg_tri;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::rotary_flow_pass::TOUCH;

/// The pose a move without one stands under (`retip::tip_of`'s own
/// fallback: world up).
const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// The smallest distance from the segment `a -> b` to the facets whose
/// boxes come within `reach` of the segment's own box (a facet farther
/// away is at least `reach` off, so it cannot lower an answer below
/// `reach`). Infinite in empty air. Non-finite input reads 0: it fails
/// every clearance test closed.
pub(super) fn seg_clearance(
    a: Point3,
    b: Point3,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    reach: f64,
) -> f64 {
    if !(a.is_finite() && b.is_finite() && reach.is_finite()) {
        return 0.0;
    }
    let (x0, x1) = (a.x.min(b.x) - reach, a.x.max(b.x) + reach);
    let (y0, y1) = (a.y.min(b.y) - reach, a.y.max(b.y) + reach);
    let (z0, z1) = (a.z.min(b.z) - reach, a.z.max(b.z) + reach);
    let mut best = f64::INFINITY;
    for (f, bx) in facets.iter().zip(boxes) {
        if x1 < bx[0] || x0 > bx[3] || y1 < bx[1] || y0 > bx[4] || z1 < bx[2] || z0 > bx[5] {
            continue;
        }
        best = best.min(seg_tri(a, b, f));
    }
    best
}

/// The ball center a move's tip and pose state (the pivot law, the
/// inverse of `retip::tip_of`).
fn center(tip: Point3, pose: [f64; 3], r: f64) -> Point3 {
    Point3::new(
        tip.x + pose[0] * r,
        tip.y + pose[1] * r,
        tip.z + pose[2] * r,
    )
}

/// The worst sideways drift of the ball center when the controller
/// blends the unit pose `p0` into `p1`: `r * (1 - cos(theta / 2))`.
fn axis_drift(p0: [f64; 3], p1: [f64; 3], r: f64) -> f64 {
    let c = (p0[0] * p1[0] + p0[1] * p1[1] + p0[2] * p1[2]).clamp(-1.0, 1.0);
    // cos(theta / 2) = sqrt((1 + cos theta) / 2)
    r * (1.0 - (0.5 * (1.0 + c)).sqrt())
}

/// The sagitta an arc move's `segments3` chord can carry: the arc's
/// true curve leaves its chords by at most this much between the exact
/// joints - the chord budget every chord honors, on the XY path
/// (`arc_chords`' own clamp) and in a vertical arc's own plane
/// (`vertical_segments` reads the same budget) alike. A proof on the
/// chord lines alone is a proof of the chords, not of the arc: on the
/// bulge's side the true sweep stands this much closer to a facet than
/// its chords do.
fn arc_dev(tol: f64) -> f64 {
    if tol.is_finite() && tol > 0.0 {
        tol
    } else {
        0.01
    }
}

/// What a move does, in the refusal's words.
fn what(k: MoveKind) -> &'static str {
    match k {
        MoveKind::Rapid => "rapid",
        MoveKind::Plunge => "plunge",
        _ => "feed move",
    }
}

/// The proof over the whole program: every move's ball sweep keeps
/// the ball radius `r` (less the oracle's float allowance) off every
/// facet, with the interpolated-axis drift added. A straight move is
/// one segment; an arc move is its own chord flattening at `tol` (the
/// codebase's one sagitta law, `Move::segments3`), each chord proved
/// like a straight move - with the arc's own deviation added: between
/// its exact joints the arc leaves its chords by up to the chord
/// budget, so the demanded clearance carries that sagitta and the box
/// pre-filter reaches that far past each chord (a facet the chords
/// pass but the bulge meets is read, never skipped). The first move
/// that cannot be proved refuses the program by name, at its own spot
/// - never posted.
pub(super) fn prove_path(
    path: &Toolpath,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    r: f64,
    tol: f64,
) -> Result<(), GenError> {
    let mut prev: Option<[f64; 3]> = None;
    for (i, m) in path.moves.iter().enumerate() {
        let p1 = m.axis.or(prev).unwrap_or(UP);
        let p0 = prev.unwrap_or(p1);
        // An arc move's chords are exact at their joints, and between
        // them the arc leaves each chord by up to the chord budget -
        // toward a facet on the bulge's side, that much closer than the
        // chord line. The proof demands the deviation of every chord,
        // and the clearance read reaches that far past the chord's own
        // box, so the facet the chords clear but the bulge meets is
        // measured, not skipped by the pre-filter.
        let dev = if m.arc.is_some() { arc_dev(tol) } else { 0.0 };
        let need = r - TOUCH + axis_drift(p0, p1, r) + dev;
        for (a, b) in m.segments3(tol) {
            let (c0, c1) = (center(a, p0, r), center(b, p1, r));
            let got = seg_clearance(c0, c1, facets, boxes, need + 1e-6);
            if got.is_nan() || need.is_nan() || got < need {
                return Err(GenError::invalid_at(
                    format!(
                        "Rotary Flow: move {} (a {}) sweeps the ball {:.4} mm off the part, inside \
                         its {r:.3} mm radius - no clear path is proved to this station; pick \
                         guides on exposed ground, raise the clearance, or use a smaller ball",
                        i + 1,
                        what(m.kind),
                        got.max(0.0),
                    ),
                    c1,
                ));
            }
        }
        prev = Some(p1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    #[test]
    fn seg_tri_reads_endpoints_edges_and_piercing() {
        let t = Triangle::new(p3(0.0, 0.0, 0.0), p3(4.0, 0.0, 0.0), p3(0.0, 4.0, 0.0));
        // Pierces the face.
        assert_eq!(seg_tri(p3(1.0, 1.0, -1.0), p3(1.0, 1.0, 1.0), &t), 0.0);
        // Above the face: the endpoint is nearest.
        assert!((seg_tri(p3(1.0, 1.0, 2.0), p3(1.0, 1.0, 3.0), &t) - 2.0).abs() < 1e-12);
        // Both endpoints far, the middle passes 0.5 over an edge: only
        // the edge pair witnesses it.
        let d = seg_tri(p3(2.0, -3.0, 0.5), p3(2.0, 3.0, 0.5), &t);
        assert!((d - 0.5).abs() < 1e-12, "{d}");
    }

    #[test]
    fn axis_drift_is_zero_for_a_held_pose_and_grows_with_the_turn() {
        assert!(axis_drift(UP, UP, 1.0).abs() < 1e-15);
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let d = axis_drift(UP, [s, 0.0, s], 1.0);
        let want = 1.0 - (std::f64::consts::PI / 8.0).cos();
        assert!((d - want).abs() < 1e-12, "{d} vs {want}");
    }

    #[test]
    fn an_arc_bulging_toward_a_facet_past_its_chords_is_refused() {
        use crate::cl::Move;
        use crate::geo2d::Point2;
        // A 1 mm ball rides a semicircular arc (r 1 about (1, 0)), pose
        // up, so the ball center traces the arc one radius above it.
        // At chord budget 0.05 the arc flattens to five chords whose
        // sagitta is 0.0489 and whose apex lands exactly mid-chord -
        // the arc leaves its chords by the full sagitta right there.
        // The facet stands 1.02 off every chord (the pre-fix proof's
        // own read, reconstructed below: past its reach, so it never
        // even measured the facet) but only 0.971 off the arc's apex -
        // inside the ball's clearance. The proof must read the arc's
        // own deviation, not its chords' lines, and refuse the move.
        let arc = Move::new(MoveKind::Feed, p3(2.0, 0.0, 0.0), p3(0.0, 0.0, 0.0), Some(100.0))
            .with_arc(Point2::new(1.0, 0.0), true);
        let path = Toolpath {
            moves: vec![arc],
            ..Toolpath::default()
        };
        let r = 1.0;
        let tol = 0.05;
        let need_old = r - TOUCH;
        let facet = Triangle::new(
            p3(-2.0, 1.971, -2.0),
            p3(6.0, 1.971, -2.0),
            p3(2.0, 1.971, 6.0),
        );
        let facets = vec![facet];
        let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
        // The true sweep violates: the arc's apex stands 0.971 off the
        // facet, inside the ball radius.
        let true_min = (0..512)
            .map(|k| {
                let th = std::f64::consts::PI * k as f64 / 511.0;
                let q = p3(1.0 + th.cos(), th.sin(), 1.0);
                seg_tri(q, q, &facet)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            true_min < need_old,
            "the arc's apex stands {true_min:.4} off the facet, clear of the {r} mm ball"
        );
        // The chords alone clear it - what the pre-fix proof saw. The
        // facet is past the chords' own reach, so its read is infinite.
        let chord_min = arc
            .segments3(tol)
            .iter()
            .map(|&(a, b)| {
                let (c0, c1) = (center(a, UP, r), center(b, UP, r));
                seg_clearance(c0, c1, &facets, &boxes, need_old + 1e-6)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            chord_min >= need_old,
            "the chords stand {chord_min:.4} off the facet - the pre-fix proof passes them"
        );
        // The proof over the arc itself refuses, by name.
        let err = prove_path(&path, &facets, &boxes, r, tol)
            .expect_err("an arc that bulges past its chords' clearance is refused");
        assert!(
            err.to_string().contains("feed move"),
            "the refusal names the move: {err}"
        );
    }
}
