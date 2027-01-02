//! The gap of a flat cut to each "Do not touch" item, in 3D (#8738), read with
//! the verifier of the items for the full tool. Each item of the operation
//! counts, at each height: also one whose top lies under the cut and one that
//! stands over the holder. Such an item has no keep-out at the cut.
//! The verifier is slow, so it is asked only for a facet that a proved bound does
//! not show to be far enough ([`Items::apart`]).
//! Provenance: our own bisection on `AvoidSpec::hits_named`; alternating projections
//! between two convex bodies (Cheney and Goldstein 1959); no vendor material.

use camcraft_sim::verify::{AvoidItem, AvoidSpec, Cutter, Warning};

use crate::cl::{Move, Toolpath};
use crate::geometry::{Point3, Triangle};

/// How near (mm) the bisection comes to the gap.
const GAP_EPS: f64 = 1e-6;

/// The most steps of [`Items::apart`] to the nearest pair of points.
const STEPS: usize = 12;

/// The most (mm) that the verifier adds to the clearance of an arc, for the chords
/// that it reads the arc by (0.002 mm of sag and a pad of 0.001 mm), rounded up.
const ARC_GROW: f64 = 0.004;

/// A flat cut, and a box in XY that holds it.
#[derive(Clone)]
pub(super) struct Cut {
    mv: Move,
    lo: [f64; 2],
    hi: [f64; 2],
    /// The lines under an arc, and the most (mm) that it stands off them.
    under: Vec<Cut>,
    off: f64,
}

impl Cut {
    pub(super) fn line(m: &Move) -> Self {
        let (a, b) = (m.from, m.to);
        Self { mv: *m, lo: [a.x.min(b.x), a.y.min(b.y)], hi: [a.x.max(b.x), a.y.max(b.y)], under: Vec::new(), off: 0.0 }
    }

    /// The arc `m`, no point of it more than `off` (mm) from `lines`.
    pub(super) fn arc(m: &Move, lines: &[Cut], off: f64) -> Self {
        let mut out = Self { under: lines.to_vec(), off, ..Self::line(m) };
        for l in lines {
            for k in 0..2 {
                out.lo[k] = out.lo[k].min(l.lo[k] - off);
                out.hi[k] = out.hi[k].max(l.hi[k] + off);
            }
        }
        out
    }
}

/// A facet or an edge of an item, with the box that holds it. An edge has its end
/// twice and no normal.
struct Part {
    pts: [[f64; 3]; 3],
    edge: bool,
    normal: [f64; 3],
    all: Bounds,
}

impl Part {
    fn of(pts: [[f64; 3]; 3], edge: bool) -> Self {
        let (u, v) = (sub(pts[1], pts[0]), sub(pts[2], pts[0]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = dot(n, n).sqrt();
        Self { pts, edge, normal: if len > 0.0 { n.map(|x| x / len) } else { [0.0; 3] }, all: Bounds::of(&pts) }
    }

    /// A point of the part that is nearest to `q`: in the facet, or on its rim.
    fn nearest(&self, q: [f64; 3]) -> [f64; 3] {
        let (n, side) = (self.normal, |k: usize| (self.pts[k], sub(self.pts[(k + 1) % 3], self.pts[k])));
        let up = dot(n, sub(q, self.pts[0]));
        let foot = along(q, n, -up);
        let inside = |k: usize| {
            let (p, e) = side(k);
            let w = sub(foot, p);
            n[0] * (e[1] * w[2] - e[2] * w[1]) + n[1] * (e[2] * w[0] - e[0] * w[2]) + n[2] * (e[0] * w[1] - e[1] * w[0]) >= 0.0
        };
        if n != [0.0; 3] && (0..3).all(inside) {
            return foot;
        }
        let rim = (0..3).map(|k| {
            let (p, e) = side(k);
            let len = dot(e, e);
            along(p, e, if len > 0.0 { (dot(sub(q, p), e) / len).clamp(0.0, 1.0) } else { 0.0 })
        });
        rim.min_by(|a, b| dot(sub(*a, q), sub(*a, q)).total_cmp(&dot(sub(*b, q), sub(*b, q)))).unwrap_or(self.pts[0])
    }
}

fn point([x, y, z]: [f64; 3]) -> Point3 {
    Point3::new(x, y, z)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `p` and `t` times `d`.
fn along(p: [f64; 3], d: [f64; 3], t: f64) -> [f64; 3] {
    [p[0] + d[0] * t, p[1] + d[1] * t, p[2] + d[2] * t]
}

/// An upright box.
#[derive(Clone, Copy)]
struct Bounds {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Bounds {
    fn of(pts: &[[f64; 3]]) -> Self {
        let mut out = Self { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3] };
        for p in pts {
            for k in 0..3 {
                out.lo[k] = out.lo[k].min(p[k]);
                out.hi[k] = out.hi[k].max(p[k]);
            }
        }
        out
    }
}

struct Item {
    parts: Vec<Part>,
    all: Bounds,
}

/// Each item of one operation, and the tool that must keep away from them.
pub(super) struct Items {
    items: Vec<Item>,
    cutter: Cutter,
    bands: Vec<(f64, f64, f64)>,
}

impl Items {
    pub(super) fn of(avoid: &AvoidSpec) -> Self {
        let item = |it: &AvoidItem| {
            let tris = it.tris.iter().map(|t| Part::of([t.a, t.b, t.c].map(|p| [p.x, p.y, p.z]), false));
            let parts: Vec<_> = tris.chain(it.edges.iter().map(|&(p, q)| Part::of([p, q, q], true))).collect();
            let ends: Vec<_> = parts.iter().flat_map(|p| [p.all.lo, p.all.hi]).collect();
            Item { all: Bounds::of(&ends), parts }
        };
        let items = avoid.items.iter().map(item).filter(|it| !it.parts.is_empty()).collect();
        Self { items, cutter: avoid.cutter, bands: avoid.tool_bands() }
    }

    /// The least gap (mm) of the tool on `lines` to each item, or up to
    /// [`GAP_EPS`] more. `None` when a gap cannot be read.
    pub(super) fn least(&self, lines: &[Cut]) -> Option<Vec<f64>> {
        self.items.iter().map(|it| self.least_to(it, lines)).collect()
    }

    /// Is `cut` not nearer to any item than the gaps in `least`?
    pub(super) fn keeps(&self, cut: &Cut, least: &[f64]) -> Option<bool> {
        for (it, &g) in self.items.iter().zip(least) {
            if self.far(cut, &it.all) < g && self.short(it.parts.iter(), cut, g)?.is_some() {
                return Some(false);
            }
        }
        Some(true)
    }

    /// Which of `lines` come nearer to an item than its gap in `least` and `by`
    /// (mm) more.
    pub(super) fn near(&self, lines: &[Cut], least: &[f64], by: f64) -> Option<Vec<bool>> {
        let far = least.iter().map(|g| g + by).collect::<Vec<_>>();
        lines.iter().map(|l| self.keeps(l, &far).map(|k| !k)).collect()
    }

    /// The least gap to one item. A line whose box is not nearer than the least
    /// gap so far is out.
    fn least_to(&self, it: &Item, lines: &[Cut]) -> Option<f64> {
        let mut order: Vec<(f64, &Cut)> = lines.iter().map(|l| (self.far(l, &it.all), l)).collect();
        order.sort_by(|m, n| m.0.total_cmp(&n.0));
        // The verifier is slow for a part that is nearer than the clearance it is
        // asked for. So each part is asked alone, the nearest one first, and only as
        // far as the least gap so far.
        let mut least = f64::INFINITY;
        for (far, l) in order {
            if far >= least {
                break;
            }
            let in_box = it.parts.iter().filter(|p| self.far(l, &p.all) < least);
            let mut near: Vec<(f64, &Part)> = in_box.map(|p| (self.apart(l, p), p)).collect();
            near.sort_by(|m, n| m.0.total_cmp(&n.0));
            for (far, part) in near {
                if far < least {
                    least = self.gap(part, l, far, least.min(self.at_most(l, part) + GAP_EPS))?;
                }
            }
        }
        Some(least)
    }

    /// The gap of the tool on `l` to `part`, or up to [`GAP_EPS`] more; `cap` when it
    /// is not less than that. It is not less than `low`.
    fn gap(&self, part: &Part, l: &Cut, low: f64, cap: f64) -> Option<f64> {
        let one = || std::iter::once(part);
        let Some(s) = self.short(one(), l, cap)? else {
            return Some(cap);
        };
        // The verifier's shortfall at a clearance is never less than the true
        // one, so the clearance less the shortfall is a lower end. Beside an
        // upright wall it is the gap itself: that is the first question.
        let (mut lo, mut hi) = ((cap - s).max(low), cap);
        let mut c = lo + GAP_EPS;
        while hi - lo > GAP_EPS {
            match self.short(one(), l, c)? {
                Some(s) => {
                    hi = c;
                    lo = lo.max(c - s);
                }
                None => lo = c,
            }
            c = 0.5 * (lo + hi);
        }
        Some(hi)
    }

    /// The verifier's largest shortfall on `l` at the clearance `c`, `Some(None)`
    /// for no hit, and `None` when it cannot judge.
    fn short<'a>(&self, parts: impl Iterator<Item = &'a Part>, l: &Cut, c: f64) -> Option<Option<f64>> {
        let mut item = AvoidItem { label: String::new(), tris: Vec::new(), edges: Vec::new() };
        for part in parts.filter(|part| self.reaches(l, part, c)) {
            let [p, q, w] = part.pts;
            if part.edge {
                item.edges.push((p, q));
            } else {
                item.tris.push(Triangle::new(point(p), point(q), point(w)));
            }
        }
        if item.tris.is_empty() && item.edges.is_empty() {
            return Some(None);
        }
        let path = Toolpath::new(vec![l.mv]);
        let hits = AvoidSpec { items: vec![item], cutter: self.cutter, clearance: c }.hits_named(&path, 0.0).ok()?;
        let shorts = hits.into_iter().filter_map(|(w, _)| if let Warning::AvoidHit { short_mm, .. } = w { Some(short_mm) } else { None });
        Some(shorts.reduce(f64::max))
    }

    /// A distance (mm) that the tool on `l` surely keeps to all in `b`: the box of
    /// the cut against `b`, less the radius of each part of the tool.
    fn far(&self, l: &Cut, b: &Bounds) -> f64 {
        let off = |k: usize, lo: f64, hi: f64| (b.lo[k] - hi).max(lo - b.hi[k]).max(0.0);
        let (xy, z) = (off(0, l.lo[0], l.hi[0]).hypot(off(1, l.lo[1], l.hi[1])), l.mv.from.z);
        let band = |&(z0, z1, r): &(f64, f64, f64)| (xy - r).max(0.0).hypot(off(2, z + z0, z + z1));
        self.bands.iter().map(band).fold(f64::INFINITY, f64::min)
    }

    /// Can the verifier hit `part` with the tool on `l` at the clearance `c`? An arc is
    /// no more than `off` from its lines.
    fn reaches(&self, l: &Cut, part: &Part, c: f64) -> bool {
        let more = c + l.off + ARC_GROW;
        self.far(l, &part.all) <= c
            && if l.under.is_empty() {
                self.apart(l, part) <= c
            } else {
                l.under.iter().any(|u| self.far(u, &part.all) <= more && self.apart(u, part) <= more)
            }
    }

    /// A distance (mm) that the tool on the line `l` surely keeps to `part`. Two convex
    /// bodies are at least as far from each other as their spans along any one direction.
    /// The direction is the one between two points that go to the nearest pair.
    fn apart(&self, l: &Cut, part: &Part) -> f64 {
        let (a, b) = ([l.mv.from.x, l.mv.from.y, 0.0], [l.mv.to.x, l.mv.to.y, 0.0]);
        let (e, z) = (sub(b, a), l.mv.from.z);
        let len = dot(e, e);
        let band = |&(z0, z1, r): &(f64, f64, f64)| {
            let mut q = part.nearest([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), z + z0]);
            let mut best = 0.0_f64;
            for _ in 0..STEPS {
                let t = if len > 0.0 { (((q[0] - a[0]) * e[0] + (q[1] - a[1]) * e[1]) / len).clamp(0.0, 1.0) } else { 0.0 };
                let foot = along(a, e, t);
                let d = (q[0] - foot[0]).hypot(q[1] - foot[1]);
                let k = if d > r { r / d } else { 1.0 };
                let p = [foot[0] + (q[0] - foot[0]) * k, foot[1] + (q[1] - foot[1]) * k, q[2].clamp(z + z0, z + z1)];
                q = part.nearest(p);
                let w = sub(p, q);
                let far = dot(w, w).sqrt();
                if far <= GAP_EPS {
                    break;
                }
                let n = w.map(|x| x / far);
                let tool = dot(n, a).min(dot(n, b)) - r * n[0].hypot(n[1]) + (n[2] * (z + z0)).min(n[2] * (z + z1));
                best = best.max(tool - part.pts.iter().map(|&v| dot(n, v)).fold(f64::NEG_INFINITY, f64::max));
                if best >= far - GAP_EPS {
                    break;
                }
            }
            best
        };
        self.bands.iter().map(band).fold(f64::INFINITY, f64::min)
    }

    /// A distance (mm) that the gap of `l` to `part` does not pass: the one of a
    /// point of `part` to the axis of the tool at the start of `l`.
    fn at_most(&self, l: &Cut, part: &Part) -> f64 {
        let p = part.pts[0];
        let at = l.mv.from;
        let off = |&(z0, z1, _): &(f64, f64, f64)| (at.z + z0 - p[2]).max(p[2] - at.z - z1).max(0.0);
        (at.x - p[0]).hypot(at.y - p[1]).hypot(self.bands.iter().map(off).fold(f64::INFINITY, f64::min))
    }
}

#[cfg(test)]
#[path = "contour_avoid_gap3_tests.rs"]
mod tests;
