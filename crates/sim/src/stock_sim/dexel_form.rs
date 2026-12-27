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
//! - **Climbing: each convex piece has one minimum**, found as the
//!   tapered tip finds it (`dexel_tip`). A piece whose lowest possible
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
    for p in form.split() {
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
        cut = cut.min(golden(&f, w0, w1));
    }
    Some(cut)
}
