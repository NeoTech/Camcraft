//! Compact 2D bounding-volume hierarchy (BVH) with 8-sector normal pruning
//! and exact arc-to-segment clearance queries for wear compensation (#9911).
//!
//! Provenance: standard 2D AABB binary bounding-volume hierarchy over line
//! segments with conservative octant normal bitmasks and exact closed-form
//! circular-arc to line-segment Euclidean distance; clean-room model,
//! no vendor material consulted.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::cl::Move;
use crate::geo2d::{Point2, Region, segment_gap};
use crate::geometry::Point3;

use super::contour::air_side;
use super::contour_chain_room::SidedWall;
use super::contour_comp_wear_gap::move_tangent;
use super::ring::dist;

const LEAF_CAP: usize = 8;
const MAX_DEPTH: usize = 48;

#[derive(Clone, Copy)]
struct WallEdge { a: Point2, b: Point2, n: Point2, pad: f64 }

#[derive(Clone, Copy)]
struct BvhNode { bounds: [f64; 4], max_pad: f64, norm_mask: u8, left: usize, right: usize, start: usize, len: usize }

/// Which edges [`WallBvh::clears_seg`] may skip as the move's own cut wall.
#[derive(Clone, Copy)]
pub(super) enum SkipRule {
    /// Check every wall edge in the BVH (G41/G40 straights and cross-chain checks).
    None,
    /// Skip edges whose air normal aligns with the move's own air normal (wall moves).
    SameNormal(Point2),
    /// Open own-wall move: skip aligned edges and forgive nominal `ARC_TOL`
    /// chord sagitta on outside corners whose distance grows with `+d`.
    OwnOpen { n: Point2, orig: (Point2, Point2), d: f64, min_gap: f64 },
    /// Skip own-wall edges touching the lead seam `pt` aligned within 0.8 deg
    /// (`dot > 0.9999`), or smooth curved-wall chords (`dot > 0.97`, <= 14 deg)
    /// while the shortfall stays within 6 um (`gap >= req - 0.006`).
    AtSeam { pt: Point2, n: Point2, tol: f64 },
}

/// Which edges [`WallBvh::clears_arc`] may skip for an offset XY arc.
#[derive(Clone, Copy)]
pub(super) enum ArcSkipRule {
    /// Check every wall edge in the BVH (cross-chain checks).
    None,
    /// Skip own-wall chords aligned with the arc's air normal at the closest angle,
    /// and on open outward rolls (`!inward && inner_r >= 0`) skip the corner/boss
    /// inside `inner_r = (r_orig - base_r).max(0) + 0.006`.
    OwnWall { inward: bool, inner_r: f64 },
    /// Skip only own-wall edges touching the lead arc's wall seam.
    Seam(SkipRule),
}

/// Static 2D BVH over wall segments enabling O(log M) clearance queries with
/// conservative 8-sector normal pruning for same-wall skipping.
pub(super) struct WallBvh {
    edges: Vec<WallEdge>,
    nodes: Vec<BvhNode>,
}

fn xy(q: Point3) -> Point2 { Point2::new(q.x, q.y) }
fn left(v: Point2) -> Point2 { Point2::new(-v.y, v.x) }
fn right(v: Point2) -> Point2 { Point2::new(v.y, -v.x) }

fn unit(a: Point2, b: Point2) -> Option<Point2> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx.hypot(dy);
    (l.is_finite() && l > 1e-12).then(|| Point2::new(dx / l, dy / l))
}

fn sector_bit(n: Point2) -> u8 {
    let ang = n.y.atan2(n.x).rem_euclid(TAU);
    1u8 << ((ang / (TAU / 8.0)).floor() as usize).min(7)
}

/// Bitmask of octants that may contain a unit normal `en` with
/// `dot(en, n) <= 0.5` (angle >= 60 deg from `n`). Each octant spans
/// +/- 22.5 deg around its midpoint, so `dot(mid, n) > 0.80` (< 36.87 deg)
/// guarantees `dot(en, n) > 0.509 > 0.5` and can be pruned conservatively.
fn opposing_mask(n: Point2) -> u8 {
    let mut mask = 0u8;
    for s in 0..8 {
        let mid = (s as f64 + 0.5) * (TAU / 8.0);
        if mid.cos() * n.x + mid.sin() * n.y <= 0.80 {
            mask |= 1u8 << s;
        }
    }
    mask
}

fn at_seam(e: &WallEdge, pt: Point2, n: Point2, tol: f64, min_dot: f64) -> bool {
    e.n.x * n.x + e.n.y * n.y > min_dot && segment_gap(pt, pt, e.a, e.b) <= tol
}

fn skip_edge(e: &WallEdge, skip: SkipRule) -> bool {
    match skip {
        SkipRule::None => false,
        SkipRule::SameNormal(n) | SkipRule::OwnOpen { n, .. } => e.n.x * n.x + e.n.y * n.y > 0.5,
        SkipRule::AtSeam { pt, n, tol } => at_seam(e, pt, n, tol, 0.9999),
    }
}

fn in_arc_sweep(ang: f64, a0: f64, dir: f64, sweep: f64) -> bool {
    let rel = if dir > 0.0 { (ang - a0).rem_euclid(TAU) } else { (a0 - ang).rem_euclid(TAU) };
    rel <= sweep + 1e-9
}

fn arc_aabb(c: Point2, r: f64, a0: f64, dir: f64, sweep: f64) -> [f64; 4] {
    let a1 = a0 + dir * sweep;
    let p0 = Point2::new(c.x + r * a0.cos(), c.y + r * a0.sin());
    let p1 = Point2::new(c.x + r * a1.cos(), c.y + r * a1.sin());
    let mut q = [p0.x.min(p1.x), p0.y.min(p1.y), p0.x.max(p1.x), p0.y.max(p1.y)];
    for (ang, px, py) in [(0.0, c.x + r, c.y), (FRAC_PI_2, c.x, c.y + r), (PI, c.x - r, c.y), (3.0 * FRAC_PI_2, c.x, c.y - r)] {
        if in_arc_sweep(ang, a0, dir, sweep) {
            q = [q[0].min(px), q[1].min(py), q[2].max(px), q[3].max(py)];
        }
    }
    q
}

fn seg_foot(p: Point2, ea: Point2, eb: Point2) -> Point2 {
    let (dx, dy) = (eb.x - ea.x, eb.y - ea.y);
    let len2 = dx * dx + dy * dy;
    if len2 > 1e-18 {
        let t = (((p.x - ea.x) * dx + (p.y - ea.y) * dy) / len2).clamp(0.0, 1.0);
        Point2::new(ea.x + t * dx, ea.y + t * dy)
    } else {
        ea
    }
}

/// Exact Euclidean distance between circular arc `(c, r, a0, dir, sweep)` and
/// segment `ea -> eb`, returning `(distance, angle_on_arc, closest_point_on_seg)`.
fn arc_seg_gap(c: Point2, r: f64, a0: f64, dir: f64, sweep: f64, ea: Point2, eb: Point2) -> (f64, f64, Point2) {
    let (dx, dy) = (eb.x - ea.x, eb.y - ea.y);
    let len2 = dx * dx + dy * dy;
    if len2 > 1e-18 {
        let (fx, fy) = (ea.x - c.x, ea.y - c.y);
        let b = 2.0 * (fx * dx + fy * dy);
        let disc = b * b - 4.0 * len2 * (fx * fx + fy * fy - r * r);
        if disc >= 0.0 {
            let sd = disc.sqrt();
            for t in [(-b - sd) / (2.0 * len2), (-b + sd) / (2.0 * len2)] {
                if (0.0..=1.0).contains(&t) {
                    let hit = Point2::new(ea.x + t * dx, ea.y + t * dy);
                    let ang = (hit.y - c.y).atan2(hit.x - c.x);
                    if in_arc_sweep(ang, a0, dir, sweep) {
                        return (0.0, ang, hit);
                    }
                }
            }
        }
    }
    let a1 = a0 + dir * sweep;
    let p0 = Point2::new(c.x + r * a0.cos(), c.y + r * a0.sin());
    let p1 = Point2::new(c.x + r * a1.cos(), c.y + r * a1.sin());
    let f0 = seg_foot(p0, ea, eb);
    let (mut best_d, mut best_a, mut best_q) = (dist(p0, f0), a0, f0);
    let f1 = seg_foot(p1, ea, eb);
    let d1 = dist(p1, f1);
    if d1 < best_d { (best_d, best_a, best_q) = (d1, a1, f1); }
    for q in [ea, eb, seg_foot(c, ea, eb)] {
        let (qdx, qdy) = (q.x - c.x, q.y - c.y);
        let dq = qdx.hypot(qdy);
        if dq > 1e-12 {
            let ang = qdy.atan2(qdx);
            if in_arc_sweep(ang, a0, dir, sweep) {
                let gap = (dq - r).abs();
                if gap < best_d { (best_d, best_a, best_q) = (gap, ang, q); }
            }
        } else if r < best_d {
            (best_d, best_a, best_q) = (r, a0 + dir * 0.5 * sweep, q);
        }
    }
    (best_d, best_a, best_q)
}

impl WallBvh {
    fn build(mut edges: Vec<WallEdge>) -> Self {
        let n = edges.len();
        if n == 0 {
            return Self { edges, nodes: Vec::new() };
        }
        let mut nodes = Vec::with_capacity(n / 2 + 1);
        build_node(&mut edges, &mut nodes, 0, n, 0);
        Self { edges, nodes }
    }

    pub(super) fn from_closed(center: &Region, inside: bool) -> Self {
        let mut edges = Vec::new();
        for l in center.loops() {
            let pts = l.points();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if let Some(u) = unit(a, b) {
                    edges.push(WallEdge { a, b, n: if inside { left(u) } else { right(u) }, pad: 0.0 });
                }
            }
        }
        Self::build(edges)
    }

    pub(super) fn from_open(wall: Option<&[Point2]>, walk: &[Move], r: f64, climb: bool) -> Self {
        let mut edges = Vec::new();
        if let Some(pts) = wall {
            for w in pts.windows(2) {
                if let Some(u) = unit(w[0], w[1]) {
                    edges.push(WallEdge { a: w[0], b: w[1], n: left(u), pad: 0.0 });
                }
            }
            return Self::build(edges);
        }
        let out_turn = |tp: Option<Point2>, tc: Option<Point2>| -> f64 {
            let (Some(p), Some(q)) = (tp, tc) else { return 0.0 };
            let ang = (p.x * q.y - p.y * q.x).atan2(p.x * q.x + p.y * q.y);
            let out = if climb { -ang } else { ang };
            if out > 1e-3 { out.min(PI - 1e-6) } else { 0.0 }
        };
        for (idx, m) in walk.iter().enumerate() {
            let (a, b) = (xy(m.from), xy(m.to));
            if let Some(arc) = m.arc {
                let r_c = dist(a, arc.center);
                if !(r_c.is_finite() && r_c > 1e-9) { continue; }
                let outward = arc.ccw == climb;
                let r_w = if outward { r_c + r } else { (r_c - r).max(0.0) };
                let (a0, a1) = ((a.y - arc.center.y).atan2(a.x - arc.center.x), (b.y - arc.center.y).atan2(b.x - arc.center.x));
                let sweep = if arc.ccw { (a1 - a0).rem_euclid(TAU) } else { (a0 - a1).rem_euclid(TAU) };
                let dir = if arc.ccw { 1.0 } else { -1.0 };
                if r_w <= 1e-6 {
                    let tm = a0 + dir * 0.5 * sweep;
                    edges.push(WallEdge { a: arc.center, b: arc.center, n: Point2::new(tm.cos(), tm.sin()), pad: 0.0 });
                    continue;
                }
                let steps = ((sweep / 0.1).ceil() as usize).clamp(1, 64);
                for i in 0..steps {
                    let t0 = a0 + dir * sweep * (i as f64 / steps as f64);
                    let t1 = a0 + dir * sweep * ((i + 1) as f64 / steps as f64);
                    let p0 = Point2::new(arc.center.x + r_w * t0.cos(), arc.center.y + r_w * t0.sin());
                    let p1 = Point2::new(arc.center.x + r_w * t1.cos(), arc.center.y + r_w * t1.sin());
                    let tm = 0.5 * (t0 + t1);
                    let ur = Point2::new(tm.cos(), tm.sin());
                    let n = if outward { Point2::new(-ur.x, -ur.y) } else { ur };
                    edges.push(WallEdge { a: p0, b: p1, n, pad: 0.0 });
                }
            } else if let Some(u) = unit(a, b) {
                let (air, len) = (air_side(u, climb), dist(a, b));
                let ta = (r * (0.5 * out_turn(idx.checked_sub(1).and_then(|j| move_tangent(&walk[j], false)), Some(u))).tan()).min(len);
                let tb = (r * (0.5 * out_turn(Some(u), walk.get(idx + 1).and_then(|n| move_tangent(n, true)))).tan()).min(len);
                if ta + tb >= len - 1e-9 {
                    let mid = Point2::new(0.5 * (a.x + b.x) - air.x * r, 0.5 * (a.y + b.y) - air.y * r);
                    edges.push(WallEdge { a: mid, b: mid, n: air, pad: 0.0 });
                } else {
                    let wa = Point2::new(a.x - air.x * r + u.x * ta, a.y - air.y * r + u.y * ta);
                    let wb = Point2::new(b.x - air.x * r - u.x * tb, b.y - air.y * r - u.y * tb);
                    edges.push(WallEdge { a: wa, b: wb, n: air, pad: 0.0 });
                }
            }
        }
        Self::build(edges)
    }

    pub(super) fn from_sided_walls(walls: &[SidedWall], self_label: Option<&str>) -> Self {
        let mut edges = Vec::new();
        for wall in walls {
            if self_label.is_some_and(|lbl| wall.label == lbl) {
                continue;
            }
            for w in wall.pts.windows(2) {
                if let Some(u) = unit(w[0], w[1]) {
                    edges.push(WallEdge { a: w[0], b: w[1], n: left(u), pad: wall.error });
                }
            }
        }
        Self::build(edges)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    fn query_leaves(&self, q: [f64; 4], want_mask: u8, need: f64, mut ok: impl FnMut(&WallEdge, f64) -> bool) -> bool {
        if self.nodes.is_empty() || need <= 0.0 {
            return true;
        }
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = self.nodes[stack[sp]];
            if (node.norm_mask & want_mask) == 0 {
                continue;
            }
            let reach = need + node.max_pad;
            let b = node.bounds;
            if q[2] + reach < b[0] || b[2] + reach < q[0] || q[3] + reach < b[1] || b[3] + reach < q[1] {
                continue;
            }
            if node.len > 0 {
                for e in &self.edges[node.start..node.start + node.len] {
                    let req = need + e.pad;
                    if q[2] + req < e.a.x.min(e.b.x) || e.a.x.max(e.b.x) + req < q[0]
                        || q[3] + req < e.a.y.min(e.b.y) || e.a.y.max(e.b.y) + req < q[1]
                    {
                        continue;
                    }
                    if !ok(e, req) { return false; }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.left;
                stack[sp + 1] = node.right;
                sp += 2;
            }
        }
        true
    }

    /// True when segment `pa -> pb` stays at least `need + edge.pad` away from
    /// every wall edge in the BVH not excluded by `skip`.
    pub(super) fn clears_seg(&self, pa: Point2, pb: Point2, skip: SkipRule, need: f64) -> bool {
        let q = [pa.x.min(pb.x), pa.y.min(pb.y), pa.x.max(pb.x), pa.y.max(pb.y)];
        let want_mask = match skip {
            SkipRule::SameNormal(n) | SkipRule::OwnOpen { n, .. } => opposing_mask(n),
            SkipRule::None | SkipRule::AtSeam { .. } => 0xFF,
        };
        self.query_leaves(q, want_mask, need, |e, req| {
            if skip_edge(e, skip) { return true; }
            let gd = segment_gap(pa, pb, e.a, e.b);
            if gd >= req { return true; }
            match skip {
                SkipRule::OwnOpen { orig: (oa, ob), d, min_gap, .. } => {
                    gd >= min_gap && gd >= segment_gap(oa, ob, e.a, e.b) + 0.85 * d - 1e-4
                }
                SkipRule::AtSeam { pt, n, tol } => gd >= req - 0.006 && at_seam(e, pt, n, tol, 0.97),
                _ => false,
            }
        })
    }

    /// True when circular arc `(c, r, a0, dir, sweep)` stays at least
    /// `need + edge.pad` away from every wall edge not excluded by `skip`,
    /// using exact closed-form arc-to-segment distance (zero chord sagitta).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn clears_arc(&self, c: Point2, r: f64, a0: f64, dir: f64, sweep: f64, skip: ArcSkipRule, need: f64) -> bool {
        let q = arc_aabb(c, r, a0, dir, sweep);
        self.query_leaves(q, 0xFF, need, |e, req| {
            if let ArcSkipRule::Seam(SkipRule::AtSeam { pt, n, tol }) = skip && at_seam(e, pt, n, tol, 0.97) {
                return true;
            }
            let (gap, ang, q_seg) = arc_seg_gap(c, r, a0, dir, sweep, e.a, e.b);
            if gap >= req { return true; }
            if let ArcSkipRule::OwnWall { inward, inner_r } = skip {
                let (ux, uy) = (ang.cos(), ang.sin());
                let (nx, ny) = if inward { (-ux, -uy) } else { (ux, uy) };
                return e.n.x * nx + e.n.y * ny > 0.5 || (!inward && inner_r >= 0.0 && dist(q_seg, c) <= inner_r);
            }
            false
        })
    }
}

fn build_node(edges: &mut [WallEdge], nodes: &mut Vec<BvhNode>, start: usize, len: usize, depth: usize) -> usize {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let (mut max_pad, mut norm_mask) = (0.0_f64, 0u8);
    for e in &edges[start..start + len] {
        b = [b[0].min(e.a.x.min(e.b.x)), b[1].min(e.a.y.min(e.b.y)), b[2].max(e.a.x.max(e.b.x)), b[3].max(e.a.y.max(e.b.y))];
        max_pad = max_pad.max(e.pad);
        norm_mask |= sector_bit(e.n);
    }
    let idx = nodes.len();
    nodes.push(BvhNode { bounds: b, max_pad, norm_mask, left: 0, right: 0, start, len });
    if len <= LEAF_CAP || depth >= MAX_DEPTH { return idx; }
    let split_x = (b[2] - b[0]) >= (b[3] - b[1]);
    let mid = len / 2;
    edges[start..start + len].select_nth_unstable_by(mid, |u, v| {
        let cu = if split_x { u.a.x + u.b.x } else { u.a.y + u.b.y };
        let cv = if split_x { v.a.x + v.b.x } else { v.a.y + v.b.y };
        cu.total_cmp(&cv)
    });
    let left = build_node(edges, nodes, start, mid, depth + 1);
    let right = build_node(edges, nodes, start + mid, len - mid, depth + 1);
    (nodes[idx].left, nodes[idx].right, nodes[idx].len) = (left, right, 0);
    idx
}

#[cfg(test)]
#[path = "contour_comp_wear_bvh_tests.rs"]
mod tests;
