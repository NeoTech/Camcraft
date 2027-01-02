//! The facets of the finished part in a tree of boxes (#8165), for the
//! flute pass ([`super::rotary_flute`]): the facets that a test does not
//! rule out, the distance from a point to the skin, and whether a point
//! stands in the part.
//!
//! Provenance: general knowledge: a tree of boxes split at the median, and
//! the parity of a ray's crossings with a closed mesh. Our own code.

use crate::geometry::{Point3, Triangle};
use crate::stock_sim::dist_pt_tri;

use super::rotary_geom::{add_s, cross, dot, p3, ray_tri, sub, unit, V3};

/// Facets in a leaf.
const LEAF: usize = 4;

/// One facet: its corners and, unless it has no area, its unit normal.
#[derive(Clone, Copy)]
pub(super) struct Facet {
    pub(super) v: [V3; 3],
    pub(super) n: Option<V3>,
}

impl Facet {
    fn mid(&self) -> V3 {
        [0, 1, 2].map(|k| (self.v[0][k] + self.v[1][k] + self.v[2][k]) / 3.0)
    }

    fn mesh(&self) -> Triangle {
        let [a, b, c] = self.v.map(|q| Point3::new(q[0], q[1], q[2]));
        Triangle::new(a, b, c)
    }
}

/// A box by its middle and its half sizes.
#[derive(Clone, Copy)]
pub(super) struct Bounds {
    mid: V3,
    half: V3,
}

impl Bounds {
    /// The point of the box nearest to `q`.
    pub(super) fn nearest(&self, q: V3) -> V3 {
        [0, 1, 2].map(|i| q[i].clamp(self.mid[i] - self.half[i], self.mid[i] + self.half[i]))
    }

    /// The least of `g . x` over the box.
    pub(super) fn least(&self, g: V3) -> f64 {
        dot(g, self.mid) - dot(g.map(f64::abs), self.half)
    }

    fn of(tris: &[Facet]) -> Self {
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for q in tris.iter().flat_map(|t| t.v) {
            for i in 0..3 {
                lo[i] = lo[i].min(q[i]);
                hi[i] = hi[i].max(q[i]);
            }
        }
        Self { mid: [0, 1, 2].map(|i| 0.5 * (lo[i] + hi[i])), half: [0, 1, 2].map(|i| 0.5 * (hi[i] - lo[i])) }
    }
}

/// A node over the facets `first..end`; its children are the next node and
/// `right`, which is 0 in a leaf.
struct Node {
    bounds: Bounds,
    first: u32,
    end: u32,
    right: u32,
}

/// The facets of the part that can be judged, in their tree.
pub(super) struct Skin {
    tris: Vec<Facet>,
    nodes: Vec<Node>,
}

impl Skin {
    /// The facets of `part` that `judged` keeps.
    pub(super) fn build(part: &[Triangle], judged: impl Fn(&[V3; 3]) -> bool) -> Self {
        let facet = |t: &Triangle| {
            let v = [p3(t.a), p3(t.b), p3(t.c)];
            judged(&v).then(|| Facet { v, n: unit(cross(sub(v[1], v[0]), sub(v[2], v[0]))) })
        };
        let mut s = Self { tris: part.iter().filter_map(facet).collect(), nodes: Vec::new() };
        if !s.tris.is_empty() {
            s.split(0, s.tris.len());
        }
        s
    }

    /// The node over `first..end` and all under it. Each split halves the
    /// count, so the depth is its logarithm.
    fn split(&mut self, first: usize, end: usize) -> u32 {
        let bounds = Bounds::of(&self.tris[first..end]);
        let at = self.nodes.len();
        self.nodes.push(Node { bounds, first: first as u32, end: end as u32, right: 0 });
        if end - first > LEAF {
            let h = bounds.half;
            let ax = if h[0] >= h[1] && h[0] >= h[2] { 0 } else if h[1] >= h[2] { 1 } else { 2 };
            let half = (end - first) / 2;
            self.tris[first..end].select_nth_unstable_by(half, |p, q| p.mid()[ax].total_cmp(&q.mid()[ax]));
            self.split(first, first + half);
            self.nodes[at].right = self.split(first + half, end);
        }
        at as u32
    }

    pub(super) fn facet(&self, k: u32) -> &Facet {
        &self.tris[k as usize]
    }

    /// Visit the facets in the boxes that `open` lets pass.
    pub(super) fn visit(&self, mut open: impl FnMut(&Bounds) -> bool, mut each: impl FnMut(u32, &Facet)) {
        let mut stack = Vec::with_capacity(32);
        if !self.nodes.is_empty() {
            stack.push(0u32);
        }
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i as usize];
            if !open(&n.bounds) {
                continue;
            }
            if n.right == 0 {
                (n.first..n.end).for_each(|k| each(k, &self.tris[k as usize]));
            } else {
                stack.extend([n.right, i + 1]);
            }
        }
    }

    /// How far the facets reach from the axis through `o` along `u`.
    pub(super) fn widest(&self, o: V3, u: V3) -> f64 {
        let off = |q: V3| {
            let w = sub(q, o);
            let p = add_s(w, u, -dot(w, u));
            dot(p, p).sqrt()
        };
        self.tris.iter().flat_map(|t| t.v).map(off).fold(0.0, f64::max)
    }

    /// The distance from `q` to the skin; infinite where there is none.
    pub(super) fn near(&self, q: V3) -> f64 {
        let best = std::cell::Cell::new(f64::INFINITY);
        let p = Point3::new(q[0], q[1], q[2]);
        self.visit(
            |b| {
                let d = sub(q, b.nearest(q));
                dot(d, d).sqrt() < best.get()
            },
            |_, t| best.set(best.get().min(dist_pt_tri(p, &t.mesh()))),
        );
        best.get()
    }

    /// Whether `q` stands in the part: an odd count of crossings on two of
    /// three rays, so one ray that runs on an edge does not decide.
    pub(super) fn holds(&self, q: V3, (e1, e2): (V3, V3)) -> bool {
        let dirs = [[0.301, 0.954], [-0.873, 0.488], [0.417, -0.909]];
        let odd = |d: &[f64; 2]| unit(add_s(e1.map(|x| x * d[0]), e2, d[1])).is_some_and(|d| self.crossings(q, d) % 2 == 1);
        dirs.iter().filter(|d| odd(d)).count() >= 2
    }

    fn crossings(&self, q: V3, d: V3) -> usize {
        let mut n = 0;
        self.visit(|b| ray_box(q, d, b), |_, t| n += usize::from(ray_tri(q, d, &t.mesh()).is_some()));
        n
    }
}

/// Whether the ray `q + t d`, t >= 0, may meet the box (a hair wider).
fn ray_box(q: V3, d: V3, b: &Bounds) -> bool {
    let (mut lo, mut hi) = (0.0f64, f64::INFINITY);
    for i in 0..3 {
        let (w, h) = (b.mid[i] - q[i], b.half[i] + 1e-9);
        if d[i].abs() < 1e-12 {
            if w.abs() > h {
                return false;
            }
            continue;
        }
        let (p, s) = (w / d[i], h / d[i].abs());
        lo = lo.max(p - s);
        hi = hi.min(p + s);
    }
    lo <= hi
}
