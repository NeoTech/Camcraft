//! The reader's columns a retained cut can reach (#5321): the exact side
//! read's broad phase tests a column only against the cuts whose reach
//! holds it.
//! Provenance: our own (the axis-aligned bound of a swept move, through the
//! cut's signed permutation).

use super::carry_history::Cut;

/// Padding on a cut's reach, mm: a column on the box's edge is read.
const REACH_PAD: f64 = 1e-6;

impl Cut {
    /// The reader's columns this cut can reach, as `[x0, x1, y0, y1]`,
    /// never smaller than the cut: its move's box (an arc's whole circle
    /// in its plane, the helix's travel along the normal), widened by the
    /// tool's radius and lowered by it (a ball rides its centre path),
    /// open up its own tool axis (the tool reaches past the stock top:
    /// `Profile::floor` takes the whole column above the floor), through
    /// the cut's signed permutation. Unbounded where it cannot be read.
    pub(super) fn reach(&self) -> [f64; 4] {
        const OPEN: [f64; 4] = [f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY];
        let m = &self.profile.motion;
        let (a, b) = (m.from, m.to);
        let mut lo = [a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)];
        let mut hi = [a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)];
        if let Some(arc) = m.arc {
            let (cu, cv) = arc.plane.center_uv(arc.center);
            let ((au, av, aw), (bu, bv, bw)) = (arc.plane.uvw(a), arc.plane.uvw(b));
            let rad = (au - cu).hypot(av - cv).max((bu - cu).hypot(bv - cv));
            let (p, q) = (arc.plane.point(cu - rad, cv - rad, aw.min(bw)), arc.plane.point(cu + rad, cv + rad, aw.max(bw)));
            for (i, (l, h)) in [(p.x, q.x), (p.y, q.y), (p.z, q.z)].into_iter().enumerate() {
                lo[i] = lo[i].min(l);
                hi[i] = hi[i].max(h);
            }
        }
        let r = self.profile.radius.max(0.0) + REACH_PAD;
        let lo = [lo[0] - r, lo[1] - r, lo[2] - r];
        let hi = [hi[0] + r, hi[1] + r, f64::INFINITY];
        let mut out = OPEN;
        for i in 0..2 {
            let row = self.frame.q[i];
            let mut axes = (0..3).filter(|&j| row[j] != 0.0);
            let (Some(j), None) = (axes.next(), axes.next()) else {
                return OPEN;
            };
            let t = if i == 0 { self.frame.t.x } else { self.frame.t.y };
            let (l, h) = if row[j] > 0.0 { (row[j] * lo[j], row[j] * hi[j]) } else { (row[j] * hi[j], row[j] * lo[j]) };
            out[2 * i] = l + t;
            out[2 * i + 1] = h + t;
        }
        if out.iter().any(|v| v.is_nan()) {
            return OPEN;
        }
        out
    }
}
