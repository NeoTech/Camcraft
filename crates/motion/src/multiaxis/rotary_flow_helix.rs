//! The continuous spiral's arc fit (#5584): where the spiral's chorded
//! stations ride ONE circle about the stated axis at one radius - a
//! revolution part's own helix - consecutive stations emit as G2/G3
//! arcs in the axis-aligned plane, the axial coordinate riding linear
//! in the sweep (the helix law of `cl::moves`), each sweep under half
//! a turn so no arc reaches its own zero-sweep whole circle. Anywhere
//! else - an oval, a lobed cam, a radius that changes along the wind,
//! an axis off the world lines - the stations stay straight chords.
//! Every emitted arc, like every chord, is proved against every facet
//! by the swept-ball guard.
//!
//! Provenance: G2/G3 helical interpolation per RS-274 / ISO 6983 (the
//! cl arc module's own plane and direction convention); the fit is
//! this codebase's own chord-budget law. No vendor material consulted.

use crate::cl::ArcPlane;
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::axis::Axis;
use super::rotary_flow_unwrap::TAU;

/// One fitted emission step: the station index it travels TO, and the
/// arc it rides (`None`: the straight chord). The first step travels
/// to station 1, the last to the final station.
pub(super) struct FitStep {
    pub to: usize,
    pub arc: Option<(Point2, bool, ArcPlane)>,
}

/// The arc plane the stated axis supports, with the circle center in
/// the plane's word order: a world-Z axis turns in XY, an X axis in
/// YZ, a Y axis in XZ. Any other direction states no arc.
fn plane_of(ax: &Axis) -> Option<(ArcPlane, Point2)> {
    let d = ax.dir;
    let o = ax.origin;
    let aligned = |c: f64| (c.abs() - 1.0).abs() < 1e-9;
    if aligned(d.z) {
        Some((ArcPlane::Xy, Point2::new(o.x, o.y)))
    } else if aligned(d.x) {
        Some((ArcPlane::Yz, Point2::new(o.y, o.z)))
    } else if aligned(d.y) {
        Some((ArcPlane::Xz, Point2::new(o.x, o.z)))
    } else {
        None
    }
}

/// The fitted emission steps over `centers`: arc runs where the
/// stations ride one circle at one radius within the chord budget
/// `tol`, lines everywhere else. The sweep cap keeps an arc's own
/// chord dip plus the pose-blend drift (`rotary_flow_guard`'s
/// interpolated-axis bound, `tool_r` the ball radius) inside the
/// budget - the same law that spaces the pass chords.
pub(super) fn fit(ax: &Axis, centers: &[Point3], tol: f64, tool_r: f64) -> Vec<FitStep> {
    let n = centers.len();
    let Some((plane, center)) = plane_of(ax).filter(|_| n >= 2) else {
        return (1..n.max(1)).map(|to| FitStep { to, arc: None }).collect();
    };
    let mut out = Vec::with_capacity(n - 1);
    let mut i = 0;
    while i + 1 < n {
        // The in-plane circle read of a station about the axis's own
        // center.
        let read = |k: usize| {
            let (u, v, w) = plane.uvw(centers[k]);
            (
                ((u - center.x).powi(2) + (v - center.y).powi(2)).sqrt(),
                (v - center.y).atan2(u - center.x),
                w,
            )
        };
        let (r0, th0, w0) = read(i);
        if !(r0.is_finite() && r0 > 1e-9 && th0.is_finite()) {
            out.push(FitStep {
                to: i + 1,
                arc: None,
            });
            i += 1;
            continue;
        }
        // The arc may stand only a quarter of the chord budget off its
        // stations (the rest buys the chord flattening and the pose
        // drift the guard demands), and may span only the sweep whose
        // pose blend stays inside that quarter: the drift is
        // `tool_r * (1 - cos(phi / 2))`.
        let gate = 0.25 * tol;
        let phi_max = 2.0 * ((1.0 - gate / tool_r.max(1e-9)).clamp(-1.0, 1.0)).acos();
        // Grow the run while every station keeps the radius, the
        // in-plane sweep stays under the cap and the direction holds.
        let mut j = i + 1;
        let mut th_prev = th0;
        let mut ccw: Option<bool> = None;
        while j < n {
            let (rj, thj_raw, _) = read(j);
            if !(rj.is_finite() && (rj - r0).abs() <= gate) {
                break;
            }
            let d = (thj_raw - th_prev).rem_euclid(TAU);
            let d = if d > std::f64::consts::PI { d - TAU } else { d };
            if !d.is_finite() || d.abs() < 1e-12 || (th_prev - th0 + d).abs() > phi_max {
                break;
            }
            let dir = d > 0.0;
            if ccw.is_some_and(|c| c != dir) {
                break;
            }
            ccw = Some(dir);
            th_prev += d;
            j += 1;
        }
        if j == i + 1 {
            out.push(FitStep {
                to: i + 1,
                arc: None,
            });
            i += 1;
            continue;
        }
        // Shrink the run until the arc's axial ride (linear in the
        // sweep) keeps every station within the chord budget - a chain
        // vertex's own v kink ends the run there. The run's stations
        // are `i ..= j - 1`: station `j` is the one that broke a gate.
        let run_end = (i + 2..=j.saturating_sub(1))
            .rev()
            .find(|&e| axial_rides_linear(centers, plane, center, i, e, th0, w0, gate))
            .unwrap_or(i + 1);
        let (_, th_e, _) = read(run_end);
        let d = (th_e - th0).rem_euclid(TAU);
        let d = if d > std::f64::consts::PI { d - TAU } else { d };
        if d.abs() < 1e-6 {
            out.push(FitStep {
                to: run_end,
                arc: None,
            });
        } else {
            out.push(FitStep {
                to: run_end,
                arc: Some((center, d > 0.0, plane)),
            });
        }
        i = run_end;
    }
    out
}

/// Does the arc from station `i` to station `e` - one circle about
/// `center` in `plane`, its axial coordinate linear in the sweep -
/// keep every station between within `tol`?
#[allow(clippy::too_many_arguments)] // one run's flat read
fn axial_rides_linear(
    centers: &[Point3],
    plane: ArcPlane,
    center: Point2,
    i: usize,
    e: usize,
    th0: f64,
    w0: f64,
    tol: f64,
) -> bool {
    let read = |k: usize| {
        let (u, v, w) = plane.uvw(centers[k]);
        ((v - center.y).atan2(u - center.x), w)
    };
    let (th_e, w_e) = read(e);
    let sweep = (th_e - th0).rem_euclid(TAU);
    let sweep = if sweep > std::f64::consts::PI {
        sweep - TAU
    } else {
        sweep
    };
    if sweep.abs() < 1e-12 {
        return true;
    }
    (i + 1..e).all(|k| {
        let (thk, wk) = read(k);
        let d = (thk - th0).rem_euclid(TAU);
        let d = if d > std::f64::consts::PI { d - TAU } else { d };
        let want = w0 + (w_e - w0) * (d / sweep);
        (wk - want).abs() <= tol
    })
}
