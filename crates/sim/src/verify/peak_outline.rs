//! Outline cutter support for [`super::Peaks`] (#10458).
//!
//! A form mill (or a flat/ball-tip taper) whose drawn outline ends up to
//! 0.5 um inside its stated radius (allowed by `form_mill::AGREE`) still
//! leaves a peak between flat cuts. For a rapid, `Cutter::lift_at` returns
//! `0.0` past the end of the outline (conservative). For a cut, returning
//! `0.0` drops the square holding the peak; this module gives cuts their
//! own lift that returns `flute_len` (the top of the flutes) past the end
//! of the outline up to the tool radius, while keeping rapid lifts safe.
//!
//! Provenance: plane geometry of the revolved meridian; our own design.

use camcraft_tools::meridian::Bound;

use super::Round;
use super::super::probe::{Atom, Cutter, rise_to};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// The cutter shape that [`super::Peaks`] knows: a ball/bull nose, or a
/// meridian outline without a pilot (#10458).
pub(super) enum End {
    Round(Round),
    Outline(OutlineEnd),
}

impl End {
    pub(super) fn of(cutter: &Cutter) -> Option<Self> {
        Round::of(cutter).map(Self::Round).or_else(|| OutlineEnd::of(cutter).map(Self::Outline))
    }

    pub(super) fn radius(&self) -> f64 {
        match self { Self::Round(r) => r.radius, Self::Outline(o) => o.radius() }
    }

    pub(super) fn max_lift(&self) -> f64 {
        match self { Self::Round(r) => r.corner, Self::Outline(o) => o.max_lift() }
    }

    pub(super) fn cut_low(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        match self { Self::Round(r) => r.lowest(s, q, near), Self::Outline(o) => o.cut_low(s, q, near) }
    }

    pub(super) fn cut_high(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        match self { Self::Round(r) => r.lowest(s, q, near), Self::Outline(o) => o.cut_high(s, q, near) }
    }

    pub(super) fn rapid_low(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        match self { Self::Round(r) => r.lowest(s, q, near), Self::Outline(o) => o.rapid_low(s, q, near) }
    }

    pub(super) fn rapid_high(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        match self { Self::Round(r) => r.lowest(s, q, near), Self::Outline(o) => o.rapid_high(s, q, near) }
    }

    pub(super) fn retraces(&self, run: &(Point3, Point3), cut: (&(Point3, Point3), f64, f64), q: Point2, hd_d: (f64, f64), tol: f64) -> bool {
        match self { Self::Round(r) => r.retraces(run, cut, q, hd_d, tol), Self::Outline(_) => false }
    }
}

/// Number of bands used to bound/sample a sloped move for an arbitrary
/// (possibly non-convex) monotone outline.
const BANDS: usize = 64;

/// A meridian cutter without a pilot band, pre-split into outer (never
/// higher than the true surface) and inner (never lower than the true
/// surface) convex atom stacks.
pub(super) struct OutlineEnd {
    radius: f64,
    flute_len: f64,
    outer: Vec<Atom>,
    inner: Vec<Atom>,
}

impl OutlineEnd {
    pub(super) fn of(cutter: &Cutter) -> Option<Self> {
        let plain = cutter.tip_angle == 0.0
            && cutter.corner_r == 0.0
            && cutter.undercut.is_none()
            && cutter.pilot.is_none();
        let outline = cutter.outline?;
        let (radius, flute_len) = (cutter.radius, cutter.flute_len);
        let ok = plain
            && radius.is_finite()
            && radius > 0.0
            && flute_len.is_finite()
            && flute_len > 0.0
            && outline.fits(radius, flute_len)
            && outline.pilot_top() == 0.0;
        if !ok {
            return None;
        }
        let outer = outline.bound_atoms(Bound::Outer)?;
        let inner = outline.bound_atoms(Bound::Inner)?;
        if outer.is_empty() || inner.is_empty() {
            return None;
        }
        Some(Self { radius, flute_len, outer, inner })
    }

    pub(super) fn radius(&self) -> f64 {
        self.radius
    }

    pub(super) fn max_lift(&self) -> f64 {
        self.flute_len
    }

    /// Cut lift at radial distance `rho` (within `self.radius`): uses the
    /// outer atom stack (lower bound on true height), and returns
    /// `self.flute_len` past the end of the drawn outline up to the tool
    /// radius so a cut never falsely claims to clear down to its tip plane
    /// at the rim (#10458).
    pub(super) fn cut_lift(&self, rho: f64) -> f64 {
        if !(rho.is_finite() && rho > 0.0) {
            return 0.0;
        }
        rise_to(&self.outer, rho).unwrap_or(self.flute_len).clamp(0.0, self.flute_len)
    }

    /// Conservative rapid lift for pruning a square: outer atoms with `0.0`
    /// past the end of the outline (matching `Cutter::lift_at`).
    pub(super) fn rapid_low_lift(&self, rho: f64) -> f64 {
        if !(rho.is_finite() && rho > 0.0) {
            return 0.0;
        }
        rise_to(&self.outer, rho).unwrap_or(0.0).clamp(0.0, self.flute_len)
    }

    /// Rapid lift for convicting a point: inner atoms, returning `None`
    /// past the end of the drawn inner outline so no steel is invented
    /// where the outline ended.
    pub(super) fn rapid_high_lift(&self, rho: f64) -> Option<f64> {
        if !rho.is_finite() {
            return None;
        }
        if rho <= 0.0 {
            return Some(0.0);
        }
        rise_to(&self.inner, rho).map(|z| z.clamp(0.0, self.flute_len))
    }

    pub(super) fn cut_low(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        self.lowest_lower(s, q, near, |r| self.cut_lift(r))
    }

    pub(super) fn cut_high(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        self.lowest_sample(s, q, near, |r| Some(self.cut_lift(r)))
    }

    pub(super) fn rapid_low(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        self.lowest_lower(s, q, near, |r| self.rapid_low_lift(r))
    }

    pub(super) fn rapid_high(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<f64> {
        self.lowest_sample(s, q, near, |r| self.rapid_high_lift(r))
    }

    fn span(&self, s: &(Point3, Point3), q: Point2, near: f64) -> Option<(f64, f64, f64, f64, f64)> {
        let (a, d) = (s.0, (s.1.x - s.0.x, s.1.y - s.0.y, s.1.z - s.0.z));
        let len2 = d.0 * d.0 + d.1 * d.1;
        if len2 <= f64::EPSILON {
            return Some((0.0, 0.0, 0.0, 0.0, 0.0));
        }
        let mid = ((q.x - a.x) * d.0 + (q.y - a.y) * d.1) / len2;
        let reach = self.radius + near;
        if reach < 0.0 {
            return None;
        }
        let off = (a.x + d.0 * mid - q.x).hypot(a.y + d.1 * mid - q.y);
        let half = ((reach * reach - off * off) / len2).sqrt();
        let (lo, hi) = ((mid - half).max(0.0), (mid + half).min(1.0));
        if half.is_nan() || lo > hi {
            return None;
        }
        Some((len2, mid, lo, hi, d.2))
    }

    fn lowest_lower(&self, s: &(Point3, Point3), q: Point2, near: f64, lift: impl Fn(f64) -> f64) -> Option<f64> {
        let (a, d) = (s.0, (s.1.x - s.0.x, s.1.y - s.0.y, s.1.z - s.0.z));
        let far = |t: f64| ((a.x + d.0 * t - q.x).hypot(a.y + d.1 * t - q.y) - near).max(0.0);
        let (len2, mid, lo, hi, dz) = self.span(s, q, near)?;
        if len2 <= f64::EPSILON {
            return (far(0.0) <= self.radius).then(|| a.z.min(s.1.z) + lift(far(0.0)));
        }
        if dz == 0.0 {
            return Some(a.z + lift(far(mid.clamp(0.0, 1.0))));
        }
        let step = (hi - lo) / BANDS as f64;
        let mut best: Option<f64> = None;
        for k in 0..BANDS {
            let u = lo + step * k as f64;
            let v = if k + 1 == BANDS { hi } else { lo + step * (k + 1) as f64 };
            let min_tip = (a.z + dz * u).min(a.z + dz * v);
            let cand = min_tip + lift(far(mid.clamp(u, v)));
            best = Some(best.map_or(cand, |b| b.min(cand)));
        }
        best
    }

    fn lowest_sample(&self, s: &(Point3, Point3), q: Point2, near: f64, lift: impl Fn(f64) -> Option<f64>) -> Option<f64> {
        let (a, d) = (s.0, (s.1.x - s.0.x, s.1.y - s.0.y, s.1.z - s.0.z));
        let far = |t: f64| ((a.x + d.0 * t - q.x).hypot(a.y + d.1 * t - q.y) - near).max(0.0);
        let (len2, mid, lo, hi, dz) = self.span(s, q, near)?;
        if len2 <= f64::EPSILON {
            return (far(0.0) <= self.radius).then(|| lift(far(0.0)).map(|l| a.z.min(s.1.z) + l)).flatten();
        }
        if dz == 0.0 {
            return lift(far(mid.clamp(0.0, 1.0))).map(|l| a.z + l);
        }
        let mut best: Option<f64> = None;
        let mut try_t = |t: f64| {
            if let Some(l) = lift(far(t)) {
                let z = a.z + dz * t + l;
                best = Some(best.map_or(z, |b| b.min(z)));
            }
        };
        try_t(mid.clamp(lo, hi));
        for k in 0..=BANDS {
            let t = lo + (hi - lo) * (k as f64 / BANDS as f64);
            try_t(t);
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_tools::form_mill::FormSpec;
    use camcraft_tools::tools::ToolKind;
    use camcraft_tools::undercut::cutter;

    fn short_form(flute: f64, end_r: f64) -> Cutter {
        let mut t = cutter(ToolKind::FormMill, 1.0, 1.0, 3.0, 30.0, 0.0);
        t.form = Some(FormSpec {
            preset: None,
            pilot_len: 0.0,
            points: vec![[0.0, 0.0, 0.0], [0.0, 0.1, 0.0], [flute, end_r, 0.0]],
        });
        (t.diameter, t.flute_len, t.shank_d, t.holder_d) = (4.0, flute, 3.0, 3.0);
        Cutter::of(&t)
    }

    #[test]
    fn short_outline_uses_flute_len_for_cuts_and_stays_safe_for_rapids() {
        let c = short_form(0.95, 1.999_999_7);
        let end = OutlineEnd::of(&c).expect("outline end");
        // Past the drawn outline (1.9999997) up to the stated radius (2.0):
        for rho in [1.999_999_9, 2.0] {
            assert_eq!(end.cut_lift(rho), 0.95, "cut_lift at {rho}");
            assert_eq!(end.rapid_low_lift(rho), 0.0, "rapid_low_lift at {rho}");
            assert_eq!(end.rapid_high_lift(rho), None, "rapid_high_lift at {rho}");
        }
        // A cut whose farthest point lands past the outline end still holds up to tip + flute_len.
        let cut = (Point3::new(-8.0, 1.999_999_9, 6.0), Point3::new(8.0, 1.999_999_9, 6.0));
        assert_eq!(end.cut_high(&cut, Point2::new(0.0, 0.0), 0.0), Some(6.95));
        // Rapid cutter lift via Cutter::lift_at remains unchanged at 0.0 past the outline end.
        assert_eq!(c.lift_at(1.999_999_9), 0.0);
    }
}
