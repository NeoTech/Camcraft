//! The cutter end shape that [`super::Peaks`] reads (#9658, #10506): a ball, a bull nose, or a
//! sharp point cone (`tip_angle`). Each shape's lift over its tip is non-decreasing and convex,
//! so ternary search finds the lowest height on a straight run and retracing follows from the
//! slope bound.
//!
//! Provenance: plane geometry of a ball, corner arc, and point cone on a straight move; our own
//! design.

use camcraft_tools::tool_sanity::is_flat_drill_angle;

use super::{SURE, flat};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::verify::laws::dist2_seg;
use crate::verify::probe::Cutter;

/// The steps of the search for the lowest place: `(2/3)^36 < 5e-7` of the segment span.
const STEPS: usize = 36;

/// The shape of the end profile over its tip.
#[derive(Clone, Copy)]
enum Shape {
    /// A ball (`corner == radius`) or a bull nose (`0 < corner < radius`).
    Round { corner: f64 },
    /// A sharp point cone: `tan_half = tan(tip_angle / 2)`, `height = radius / tan_half`.
    Cone { tan_half: f64, height: f64 },
}

/// A round or pointed end whose stated shape sits inside the flutes.
#[derive(Clone, Copy)]
pub(super) struct End {
    pub(super) radius: f64,
    shape: Shape,
}

impl End {
    /// The end of `cutter`, when it is certain. [`Cutter::judged`] has dropped a tip that
    /// does not fit the tool, so a round or pointed one here is the stated one.
    pub(super) fn of(cutter: &Cutter) -> Option<Self> {
        let plain = cutter.outline.is_none() && cutter.undercut.is_none() && cutter.pilot.is_none();
        let radius = cutter.radius;
        if !plain || !(radius.is_finite() && radius > 0.0) {
            return None;
        }
        if cutter.tip_angle != 0.0 {
            let angle = cutter.tip_angle;
            let tan_half = (angle.to_radians() * 0.5).tan();
            let height = radius / tan_half;
            let fits = angle.is_finite()
                && angle > 0.0
                && angle < 180.0
                && !is_flat_drill_angle(angle)
                && tan_half.is_finite()
                && tan_half > 0.0
                && height.is_finite()
                && height > 0.0
                && height <= cutter.flute_len;
            return fits.then_some(Self { radius, shape: Shape::Cone { tan_half, height } });
        }
        let corner = cutter.corner_r;
        let fits = corner > 0.0 && corner <= radius && corner <= cutter.flute_len;
        fits.then_some(Self { radius, shape: Shape::Round { corner } })
    }

    /// How high the end stands over its tip at its outer rim (`rho == self.radius`).
    pub(super) fn height(&self) -> f64 {
        match self.shape {
            Shape::Round { corner } => corner,
            Shape::Cone { height, .. } => height,
        }
    }

    /// How high the end stands over its tip at `rho` from the axis. It never falls, and it
    /// bends up only.
    pub(super) fn lift(&self, rho: f64) -> f64 {
        match self.shape {
            Shape::Round { corner } => {
                let e = (rho - (self.radius - corner)).clamp(0.0, corner);
                corner - (corner * corner - e * e).max(0.0).sqrt()
            }
            Shape::Cone { tan_half, height } => (rho.clamp(0.0, self.radius) / tan_half).min(height),
        }
    }

    /// The lowest place of the end over `q` on the straight run `s`, as far as the search
    /// finds it: a place where the end does stand. `near` is how much nearer the run can be;
    /// below 0 it is how much farther `q` can be, and the height is then never under the true one.
    pub(super) fn lowest(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        let (a, d) = (s.0, (s.1.x - s.0.x, s.1.y - s.0.y, s.1.z - s.0.z));
        let far = |t: f64| ((a.x + d.0 * t - q.x).hypot(a.y + d.1 * t - q.y) - near).max(0.0);
        let z = |t: f64| a.z + d.2 * t + self.lift(far(t));
        let len2 = d.0 * d.0 + d.1 * d.1;
        if len2 <= f64::EPSILON {
            // `far` is over the radius where the point can be out of reach.
            return (far(0.0) <= self.radius).then(|| z(0.0).min(z(1.0)));
        }
        let mid = ((q.x - a.x) * d.0 + (q.y - a.y) * d.1) / len2;
        let reach = self.radius + near;
        if reach < 0.0 {
            return None;
        }
        let off = (a.x + d.0 * mid - q.x).hypot(a.y + d.1 * mid - q.y);
        let half = ((reach * reach - off * off) / len2).sqrt(); // NaN out of reach
        let (mut lo, mut hi) = ((mid - half).max(0.0), (mid + half).min(1.0));
        if half.is_nan() || lo > hi {
            return None;
        }
        if d.2 == 0.0 {
            return Some(z(mid.clamp(0.0, 1.0)));
        }
        // The height bends up only along the run, so the thirds close in on the lowest place.
        for _ in 0..STEPS {
            let (u, v) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if z(u) <= z(v) { hi = v } else { lo = u }
        }
        Some(z(lo).min(z(hi)))
    }

    /// Whether the cut `cut` came along the rapid `run` itself, or close beside it, on all of it that can be the
    /// lowest place over a point within `hd` of `q`. Then the same end left nothing there over the rapid and `tol`.
    /// On a level run the nearest place is the lowest one, and it moves by `hd` at most; else each place in reach counts.
    /// The cut is read `near` nearer and `off` higher than its run.
    pub(super) fn retraces(&self, run: &(Point3, Point3), (cut, near, off): (&(Point3, Point3), f64, f64), q: Point2, (hd, d): (f64, f64), tol: f64) -> bool {
        let (at, len) = nearest(run, q);
        let level = run.0.z == run.1.z || len <= SURE;
        let half = if level { hd } else { d + hd } / len.max(SURE);
        let out = (dist2_seg(q, flat(&run.0), flat(&run.1)).sqrt() + hd).min(d);
        let rho = if level { out } else { d };
        [at - half, at + half].into_iter().all(|t| {
            let on = place(run, t.clamp(0.0, 1.0));
            let low = if len <= SURE { run.0.z.min(run.1.z) } else { on.z };
            let by = place(cut, nearest(cut, flat(&on)).0);
            let aside = ((by.x - on.x).hypot(by.y - on.y) - near).max(0.0);
            rho + aside <= self.radius && by.z + off + self.lift(rho + aside) - self.lift(rho) <= low + tol - SURE
        })
    }
}

/// How far along `s` (0 to 1) the nearest place to `q` is in plan, and the length of `s` there.
pub(super) fn nearest(s: &(Point3, Point3), q: Point2) -> (f64, f64) {
    let (dx, dy) = (s.1.x - s.0.x, s.1.y - s.0.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > f64::EPSILON { ((q.x - s.0.x) * dx + (q.y - s.0.y) * dy) / len2 } else { 0.0 };
    (t.clamp(0.0, 1.0), len2.sqrt())
}

/// The place at `t` of `s`.
pub(super) fn place(s: &(Point3, Point3), t: f64) -> Point3 {
    let (d, a) = ((s.1.x - s.0.x, s.1.y - s.0.y, s.1.z - s.0.z), s.0);
    Point3::new(a.x + d.0 * t, a.y + d.1 * t, a.z + d.2 * t)
}
