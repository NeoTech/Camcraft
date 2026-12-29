//! The column engine's form mill atom (#3371): an outline swept along a
//! chord or an XY arc, the lowest steel over every column. The outline
//! and its bounds are `form_outline`'s.
//!
//! Provenance: the union law (the lowest steel of a union is the least
//! of its parts), and the reach, golden-section and arc laws of `dexel`,
//! `dexel_bull` and `dexel_arc`. Our own design; no vendor material.
//!
//! ## The law here
//!
//! - **Level or straight down: one reading.** `lift` never falls with the
//!   distance from the axis, so the closest approach or a window end
//!   holds the minimum. The exact outline is read there.
//! - **Climbing: each convex piece has one minimum.** On a chord a cone
//!   states it in closed form (`cone_low`), so the many cones of a split
//!   concave arc need no search; an arc piece is searched as the tapered
//!   tip is (`dexel_tip`). A piece whose lowest possible
//!   steel is not under the cut already found is left out: it cannot
//!   lower the column.

use super::dexel::{reach, Dexel};
use super::dexel_arc::{column_cut, ArcSweep, Atom};
use super::dexel_bull::golden;
use super::form_outline::FormCut;

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

impl Dexel {
    /// Lower every column within `r` of the box `(x0, x1, y0, y1)` to
    /// `cut(x, y)`, where that is finite.
    fn lower_near(&mut self, (x0, x1, y0, y1): (f64, f64, f64, f64), r: f64, cut: impl Fn(f64, f64) -> f64) {
        let fx = |v: f64| ((v - self.x0) / self.cell).floor();
        let fy = |v: f64| ((v - self.y0) / self.cell).floor();
        let lo_x = fx(x0 - r).max(0.0) as usize;
        let hi_x = fx(x1 + r).clamp(0.0, self.nx as f64 - 1.0) as usize;
        let lo_y = fy(y0 - r).max(0.0) as usize;
        let hi_y = fy(y1 + r).clamp(0.0, self.ny as f64 - 1.0) as usize;
        if lo_x >= self.nx || lo_y >= self.ny {
            return;
        }
        for iy in lo_y..=hi_y {
            for ix in lo_x..=hi_x {
                let q = self.center(ix, iy);
                let z = cut(q.x, q.y);
                if z.is_finite() {
                    self.lower(ix + iy * self.nx, z);
                }
            }
        }
    }

    /// The form mill's tip travels the straight, Z-linear chord `a -> b`.
    fn cut_form(&mut self, a: Point3, b: Point3, form: &FormCut) {
        let r = form.outline.radius();
        let bounds = (a.x.min(b.x), a.x.max(b.x), a.y.min(b.y), a.y.max(b.y));
        self.lower_near(bounds, r, |x, y| chord_cut(form, a, b, x - a.x, y - a.y).unwrap_or(f64::INFINITY));
    }

    /// One move of a form mill, TIP positions. XY arcs sweep the true arc
    /// (`dexel_arc`), XZ and YZ arcs their own 3-D chords.
    pub(super) fn subtract_form(&mut self, m: &Move, form: &FormCut, chord_tol: f64) {
        if m.kind == MoveKind::Rapid || !m.is_finite() {
            return;
        }
        let Some(arc) = m.arc else {
            self.cut_form(m.from, m.to, form);
            return;
        };
        if !arc.plane.is_xy() {
            for (a, b) in super::arc_true::arc_chords3(m, chord_tol) {
                self.cut_form(a, b, form);
            }
            return;
        }
        let Some(sw) = ArcSweep::of(m, arc) else {
            self.cut_form(m.from, m.to, form);
            return;
        };
        let level = m.from.z == m.to.z;
        let pieces = if level { form.exact() } else { form.split() };
        let low = m.from.z.min(m.to.z);
        self.lower_near(sw.bbox(), form.outline.radius(), |x, y| {
            // No point of the arc is nearer than its whole circle.
            let near = (sw.rad - (x - sw.ox).hypot(y - sw.oy)).abs();
            let mut cut = f64::INFINITY;
            for p in pieces.iter().filter(|p| near <= p.r1) {
                if low + p.lift(near) < cut {
                    cut = cut.min(column_cut(&sw, x, y, p.r1, Atom::Form(*p)));
                }
            }
            cut
        });
    }
}

/// The lowest steel that the chord `a -> b` puts over the column at
/// `(wx, wy)` from `a`; `None` when the bit never reaches it.
fn chord_cut(form: &FormCut, a: Point3, b: Point3, wx: f64, wy: f64) -> Option<f64> {
    let (dx, dy, k) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let r = form.outline.radius();
    let (t0, t1) = reach(wx, wy, dx, dy, r)?;
    let dd = dx * dx + dy * dy;
    let rho = |t: f64| (wx - dx * t).hypot(wy - dy * t);
    let near = if dd > f64::EPSILON { (wx * dx + wy * dy) / dd } else { 0.0 };
    // The outline itself at the ends and at the closest approach.
    let real = |t: f64| form.outline.lift(rho(t).min(r)).map_or(f64::INFINITY, |l| a.z + k * t + l);
    let mut cut = real(t0).min(real(t1)).min(real(near.clamp(t0, t1)));
    if dd <= f64::EPSILON || k == 0.0 {
        return Some(cut);
    }
    // The pieces stand one over the other, so the first that starts too high
    // ends the search.
    let (low, least) = (a.z + (k * t0).min(k * t1), rho(near.clamp(t0, t1)));
    for p in form.split() {
        if low + p.z0 >= cut {
            break;
        }
        if least > p.r1 || low + p.lift(least) >= cut {
            continue;
        }
        let Some((w0, w1)) = reach(wx, wy, dx, dy, p.r1) else { continue };
        let f = |t: f64| a.z + k * t + p.lift(rho(t));
        let c = near.clamp(w0, w1);
        if a.z + (k * w0).min(k * w1) + p.lift(rho(c)) >= cut {
            continue;
        }
        cut = cut.min(f(w0)).min(f(w1)).min(f(c));
        if let Some((e0, e1)) = reach(wx, wy, dx, dy, p.r0) {
            cut = cut.min(f(e0)).min(f(e1));
        }
        // A flat face is lowest at an end of its window, read above.
        if let Some(cot) = p.slope() {
            cut = cut.min(f(cone_low(k, dd.sqrt(), cot, rho(near), near).clamp(w0, w1)));
        } else if !p.is_face() {
            cut = cut.min(golden(&f, w0, w1));
        }
    }
    Some(cut)
}

/// Where a cone of slope `cot` puts its lowest steel over a column `off` mm
/// beside the line of a chord that climbs `k` over `len` mm: the zero of the
/// derivative of `k t + cot * hypot(off, len (t - near))`. A chord as steep as
/// the cone, or steeper, has no zero: its low end holds the lowest steel.
fn cone_low(k: f64, len: f64, cot: f64, off: f64, near: f64) -> f64 {
    let g = k / (len * cot);
    let rest = 1.0 - g * g;
    if rest > 0.0 { near - off * g / (rest.sqrt() * len) } else { f64::NEG_INFINITY.copysign(-k) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The closed form holds the lowest steel of a cone, against a search of
    /// the same convex function.
    #[test]
    fn a_cones_lowest_steel_is_stated_in_closed_form() {
        let mut inside = 0;
        for k in [-9.0, -2.0, -0.3, 0.3, 2.0, 9.0] {
            for cot in [0.02, 0.6, 1.7, 40.0] {
                for (len, off, near) in [(0.4, 0.0, 0.5), (0.4, 1.3, -2.0), (6.0, 2.5, 0.4), (30.0, 0.01, 0.7)] {
                    let f = |t: f64| k * t + cot * f64::hypot(off, len * (t - near));
                    let at = cone_low(k, len, cot, off, near);
                    let (got, want) = (f(at.clamp(0.0, 1.0)), golden(&f, 0.0, 1.0).min(f(0.0)).min(f(1.0)));
                    assert!((got - want).abs() < 1e-9, "k {k} cot {cot} len {len} off {off} near {near}: {got} vs {want}");
                    inside += usize::from(at > 0.0 && at < 1.0);
                }
            }
        }
        assert!(inside > 20, "{inside} inside the chord");
    }
}
