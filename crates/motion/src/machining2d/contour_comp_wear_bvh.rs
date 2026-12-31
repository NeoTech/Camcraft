//! Compact 2D bounding-volume hierarchy (BVH) with 8-sector normal pruning
//! for fast wear-compensation wall and lead clearance queries (#9911).
//!
//! Provenance: standard 2D AABB binary bounding-volume hierarchy over line
//! segments with conservative octant normal bitmasks; clean-room model,
//! no vendor material consulted.

use std::f64::consts::TAU;

use crate::cl::Move;
use crate::geo2d::{Point2, Region, segment_gap};
use crate::geometry::Point3;

use super::contour::air_side;
use super::contour_chain_room::SidedWall;
use super::ring::dist;

const LEAF_CAP: usize = 8;
const MAX_DEPTH: usize = 48;

/// One oriented 2D wall segment with its unit air-side normal and any extra
/// chord-approximation padding (`0.0` for exact polygon regions).
#[derive(Clone, Copy)]
struct WallEdge {
    a: Point2,
    b: Point2,
    n: Point2,
    pad: f64,
}

#[derive(Clone, Copy)]
struct BvhNode {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    max_pad: f64,
    norm_mask: u8,
    left: usize,
    right: usize,
    start: usize,
    len: usize,
}

/// Which edges [`WallBvh::clears_seg`] may skip as the move's own cut wall.
#[derive(Clone, Copy)]
pub(super) enum SkipRule {
    /// Check every wall edge in the BVH (used for G41/G40 straights and cross-chain checks).
    None,
    /// Skip edges whose air normal aligns with the move's own air normal (wall moves).
    SameNormal(Point2),
    /// Skip only own-wall edges touching the lead seam `pt` with aligned normal `n`
    /// (prevents polygon-chord sagitta at a curved wall seam without skipping any rib or island).
    AtSeam { pt: Point2, n: Point2, tol: f64 },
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
    let idx = ((ang / (TAU / 8.0)).floor() as usize).min(7);
    1u8 << idx
}

/// Bitmask of octants that may contain a unit normal `en` with
/// `dot(en, n) <= 0.5` (angle >= 60 deg from `n`). Since each octant spans
/// +/- 22.5 deg around its midpoint, an octant whose midpoint has
/// `dot(mid, n) > 0.80` (< 36.87 deg) lies strictly inside < 59.4 deg
/// (`dot > 0.509 > 0.5`) and can be pruned conservatively.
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
        for m in walk {
            let (a, b) = (xy(m.from), xy(m.to));
            if let Some(arc) = m.arc {
                let r_c = dist(a, arc.center);
                if !(r_c.is_finite() && r_c > 1e-9) {
                    continue;
                }
                let outward = arc.ccw == climb;
                let r_w = if outward { r_c + r } else { (r_c - r).max(0.0) };
                let a0 = (a.y - arc.center.y).atan2(a.x - arc.center.x);
                let a1 = (b.y - arc.center.y).atan2(b.x - arc.center.x);
                let sweep = if arc.ccw { (a1 - a0).rem_euclid(TAU) } else { (a0 - a1).rem_euclid(TAU) };
                let steps = ((sweep / 0.1).ceil() as usize).clamp(1, 64);
                let dir = if arc.ccw { 1.0 } else { -1.0 };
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
                let air = air_side(u, climb);
                let wa = Point2::new(a.x - air.x * r, a.y - air.y * r);
                let wb = Point2::new(b.x - air.x * r, b.y - air.y * r);
                edges.push(WallEdge { a: wa, b: wb, n: air, pad: 0.0 });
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

    /// True when segment `pa -> pb` stays at least `need + edge.pad` away from
    /// every wall edge in the BVH not excluded by `skip`.
    pub(super) fn clears_seg(&self, pa: Point2, pb: Point2, skip: SkipRule, need: f64) -> bool {
        if self.nodes.is_empty() || need <= 0.0 {
            return true;
        }
        let q_min_x = pa.x.min(pb.x);
        let q_max_x = pa.x.max(pb.x);
        let q_min_y = pa.y.min(pb.y);
        let q_max_y = pa.y.max(pb.y);
        let want_mask = match skip {
            SkipRule::SameNormal(n) => opposing_mask(n),
            SkipRule::None | SkipRule::AtSeam { .. } => 0xFF,
        };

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
            if q_max_x + reach < node.min_x
                || node.max_x + reach < q_min_x
                || q_max_y + reach < node.min_y
                || node.max_y + reach < q_min_y
            {
                continue;
            }
            if node.len > 0 {
                for e in &self.edges[node.start..node.start + node.len] {
                    match skip {
                        SkipRule::None => {}
                        SkipRule::SameNormal(n) if e.n.x * n.x + e.n.y * n.y > 0.5 => continue,
                        SkipRule::AtSeam { pt, n, tol }
                            if e.n.x * n.x + e.n.y * n.y > 0.5 && segment_gap(pt, pt, e.a, e.b) <= tol =>
                        {
                            continue;
                        }
                        _ => {}
                    }
                    let req = need + e.pad;
                    if q_max_x + req < e.a.x.min(e.b.x)
                        || e.a.x.max(e.b.x) + req < q_min_x
                        || q_max_y + req < e.a.y.min(e.b.y)
                        || e.a.y.max(e.b.y) + req < q_min_y
                    {
                        continue;
                    }
                    if segment_gap(pa, pb, e.a, e.b) < req {
                        return false;
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.left;
                stack[sp + 1] = node.right;
                sp += 2;
            }
        }
        true
    }
}

fn build_node(edges: &mut [WallEdge], nodes: &mut Vec<BvhNode>, start: usize, len: usize, depth: usize) -> usize {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let (mut max_pad, mut norm_mask) = (0.0_f64, 0u8);
    for e in &edges[start..start + len] {
        min_x = min_x.min(e.a.x.min(e.b.x));
        min_y = min_y.min(e.a.y.min(e.b.y));
        max_x = max_x.max(e.a.x.max(e.b.x));
        max_y = max_y.max(e.a.y.max(e.b.y));
        max_pad = max_pad.max(e.pad);
        norm_mask |= sector_bit(e.n);
    }
    let idx = nodes.len();
    nodes.push(BvhNode { min_x, min_y, max_x, max_y, max_pad, norm_mask, left: 0, right: 0, start, len });
    if len <= LEAF_CAP || depth >= MAX_DEPTH {
        return idx;
    }
    let split_x = (max_x - min_x) >= (max_y - min_y);
    let mid = len / 2;
    edges[start..start + len].select_nth_unstable_by(mid, |u, v| {
        let cu = if split_x { u.a.x + u.b.x } else { u.a.y + u.b.y };
        let cv = if split_x { v.a.x + v.b.x } else { v.a.y + v.b.y };
        cu.total_cmp(&cv)
    });
    let left = build_node(edges, nodes, start, mid, depth + 1);
    let right = build_node(edges, nodes, start + mid, len - mid, depth + 1);
    nodes[idx].left = left;
    nodes[idx].right = right;
    nodes[idx].len = 0;
    idx
}
