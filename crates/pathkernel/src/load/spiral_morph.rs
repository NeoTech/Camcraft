//! The morph of the Offset rings spiral (#3933, #4714): one revolution that
//! leaves one level ring at its seam and arrives on the seam of the next
//! ring out, traced through the offsets between the two rings, and the
//! check that the revolution stays in the band between them (so that it
//! stays in the cutter-centre area).
//! Provenance: the spiral from consecutive offsets, each revolution a blend
//! of one offset into the next by arc length (Held & Spielberger 2009, "A
//! smooth spiral tool path for high speed machining of 2D pocket-shaped
//! objects", Computer-Aided Design 41(7)); the blend read along the
//! clearance lines of the distance to the walls, through the offsets at the
//! depths between the two rings, as the spiral morph between successive
//! offset contours (Held & Spielberger 2009; the iso-contour interpolation
//! of Bieterman & Sandstrom 2003, "A curvilinear tool-path method for
//! pocket machining", J. Manuf. Sci. Eng. 125(4)), each clearance line
//! traced by nearest points from offset to offset (our discretisation);
//! the cut of small local loops (Choi & Park 1999, "A pair-wise offset
//! algorithm for 2D point-sequence curve", Computer-Aided Design 31(12));
//! the proper-crossing test of two segments by orientation signs (any
//! computational geometry text, e.g. de Berg et al., "Computational
//! Geometry", ch. 2). No vendor material consulted.

use std::collections::HashMap;

use super::rings::geo;
use crate::verdict::Refusal;
use crate::{Point2, Region};

/// The offsets between two levels stand at most this share of the load
/// width apart (#4714): a trace from offset to offset then bends with the
/// band, not across it.
const SUB_PER_AE: f64 = 0.125;
/// The most offsets between two levels.
const MAX_SUB: usize = 32;

/// What the revolutions read the offsets between two levels from: the
/// cutter-centre area, the depth of each level, the load width, the edge
/// split and the way round of the wall ring.
pub(super) struct Band {
    pub(super) center: Region,
    pub(super) depths: Vec<f64>,
    pub(super) ae: f64,
    pub(super) fine: f64,
    pub(super) ccw: bool,
}

impl Band {
    /// The closed walks of the offsets strictly between the level `inner`
    /// and the level `outer` (inner first): at each depth the loop that
    /// holds `a0`, a point of the inner level, split as finely as the
    /// levels and the same way round as the wall ring.
    pub(super) fn between(&self, inner: usize, outer: usize, a0: Point2) -> Result<Vec<Vec<Point2>>, Refusal> {
        let (Some(&di), Some(&dout)) = (self.depths.get(inner), self.depths.get(outer)) else { return Ok(Vec::new()) };
        let gap = di - dout;
        if !(gap.is_finite() && gap > 0.0 && self.ae > 0.0) {
            return Ok(Vec::new());
        }
        let parts = (gap / (SUB_PER_AE * self.ae)).ceil().clamp(1.0, MAX_SUB as f64) as usize;
        let mut out = Vec::with_capacity(parts.saturating_sub(1));
        for i in 1..parts {
            let d = di - gap * i as f64 / parts as f64;
            let level = geo(self.center.offset(-d))?;
            let Some(l) = level.loops().iter().find(|l| l.area() > 0.0 && inside(a0, l.points())) else { continue };
            let mut pts = densify(l.points(), self.fine);
            if (l.area() > 0.0) != self.ccw {
                pts.reverse();
            }
            out.push(lap_from(&pts, 0));
        }
        Ok(out)
    }
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The ring `pts` (open, closing edge implied) with each edge longer than
/// `most` split evenly; its points and their order kept.
pub(super) fn densify(pts: &[Point2], most: f64) -> Vec<Point2> {
    let n = pts.len();
    if n < 2 || !(most.is_finite() && most > 0.0) {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        out.push(a);
        let parts = (dist(a, b) / most).ceil().clamp(1.0, 1e5) as usize;
        for j in 1..parts {
            let t = j as f64 / parts as f64;
            out.push(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
    }
    out
}

/// The ring `pts` (open) walked closed from index `k`: `n + 1` points, the
/// first repeated last.
pub(super) fn lap_from(pts: &[Point2], k: usize) -> Vec<Point2> {
    let n = pts.len();
    if n == 0 {
        return Vec::new();
    }
    (0..=n).map(|j| pts[(k + j) % n]).collect()
}

/// The vertex of `pts` nearest `p` (the first one on a tie).
pub(super) fn nearest(pts: &[Point2], p: Point2) -> usize {
    (0..pts.len()).min_by(|&i, &j| dist(pts[i], p).total_cmp(&dist(pts[j], p))).unwrap_or(0)
}

/// The nearest point of the closed walk `walk` to `p` (`p` itself for an
/// empty walk), read from the grid `g` of its segments: the cell rings
/// round `p` are read outward until no nearer point can be in the next
/// ring (each point there is at least `ring` cells away).
fn project(g: &SegGrid, p: Point2) -> Point2 {
    let mut best = (f64::INFINITY, p);
    let (cx, cy) = (g.key(p.x), g.key(p.y));
    let (x0, x1, y0, y1) = g.keys;
    let span = [cx - x0, x1 - cx, cy - y0, y1 - cy].into_iter().fold(0i64, |m, v| m.max(v.saturating_abs()));
    for ring in 0..=span.saturating_add(1) {
        for key in ring_cells(cx, cy, ring) {
            for &i in g.buckets.get(&key).into_iter().flatten() {
                let (a, c) = g.segs[i];
                let q = foot(a, c, p);
                let d = dist(p, q);
                if d < best.0 {
                    best = (d, q);
                }
            }
        }
        if best.0 <= ring as f64 * g.cell {
            return best.1;
        }
    }
    // A segment kept out of the cells (past the cap): read each one.
    for &(a, c) in &g.segs {
        let q = foot(a, c, p);
        if dist(p, q) < best.0 {
            best = (dist(p, q), q);
        }
    }
    best.1
}

/// The cells of the square ring `ring` cells round the cell `(cx, cy)`.
fn ring_cells(cx: i64, cy: i64, ring: i64) -> Vec<(i64, i64)> {
    if ring == 0 {
        return vec![(cx, cy)];
    }
    let mut out = Vec::with_capacity(usize::try_from(8 * ring).unwrap_or(0));
    for d in -ring..=ring {
        out.extend([(cx + d, cy - ring), (cx + d, cy + ring)]);
    }
    for d in (1 - ring)..ring {
        out.extend([(cx - ring, cy + d), (cx + ring, cy + d)]);
    }
    out
}

/// The foot of `p` on the segment `a-c`.
fn foot(a: Point2, c: Point2, p: Point2) -> Point2 {
    let (dx, dy) = (c.x - a.x, c.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + dx * t, a.y + dy * t)
}

/// One revolution: it leaves the closed walk `a` (first point repeated
/// last) at `a[0]` and arrives on `b[0]` of the closed walk `b` (the same
/// way round, `b[0]` the vertex nearest `a[0]`). Each point of `b` is
/// paired with its foot point on `a` (an offset point and the point of the
/// inner offset that it stands over), and the walk runs from the foot to
/// the point by the share of `b`'s arc length walked: a corner of `b` is
/// reached from the corner of `a` below it, not cut across.
#[cfg(test)]
pub(super) fn revolution(a: &[Point2], b: &[Point2]) -> Vec<Point2> {
    revolution_through(&[a.to_vec()], b, 0.0)
}

/// One revolution from the closed walk `levels[0]` into `b` through the
/// closed walks `levels[1..]` of the offsets between them (#4714; inner
/// first, each inside the next). Each point `b[j]` is traced inward from
/// offset to offset, each trace point the nearest point of the next offset
/// in: the trace follows the clearance line of `b[j]` (the steepest path of
/// the distance to the walls) back to `levels[0]`. At the share `t` of
/// `b`'s arc length walked, the walk stands on that trace at the offset
/// `t` of the way out. With no offset between (`levels` = `[a]`), the trace
/// is the foot of `b[j]` on `a` and the point `b[j]` itself. A trace that
/// bends along a thin arm of `b` keeps the walk inside the arm, where one
/// straight step from the foot on `a` would cut across a wall. A small loop
/// of the walk (a trace that steps back, at most `loop_most` mm round) is
/// cut out ([`untangle`]).
pub(super) fn revolution_through(levels: &[Vec<Point2>], b: &[Point2], loop_most: f64) -> Vec<Point2> {
    let (Some(a0), Some(&seam)) = (levels.first().and_then(|a| a.first().copied()), b.first()) else { return Vec::new() };
    let total: f64 = b.windows(2).map(|s| dist(s[0], s[1])).sum();
    if total <= 1e-9 {
        return vec![a0, seam];
    }
    let near: Vec<SegGrid> = levels.iter().map(|l| SegGrid::new(&l.windows(2).map(|s| (s[0], s[1])).collect::<Vec<_>>())).collect();
    let steps = near.len() as f64;
    let mut out = Vec::with_capacity(b.len() + 1);
    out.push(a0);
    let mut acc = 0.0;
    for j in 1..b.len() {
        acc += dist(b[j - 1], b[j]);
        let s = (acc / total).clamp(0.0, 1.0) * steps;
        // The offset step that holds `s`: from `levels[i]` out to the next.
        let i = (s.floor() as usize).min(near.len() - 1);
        let u = s - i as f64;
        let mut outer = b[j];
        for n in near[i + 1..].iter().rev() {
            outer = project(n, outer);
        }
        let f = project(&near[i], outer);
        let p = Point2::new(f.x + (outer.x - f.x) * u, f.y + (outer.y - f.y) * u);
        if out.last().is_none_or(|&l: &Point2| dist(l, p) > 1e-6) {
            out.push(p);
        }
    }
    // The last point of `b` is its seam again: the walk ends exactly there.
    if let Some(l) = out.last_mut()
        && dist(*l, seam) <= 1e-6
    {
        *l = seam;
    } else {
        out.push(seam);
    }
    untangle(out, loop_most)
}

/// Where the segments `a-b` and `c-d` cross (they cross, [`crosses`]).
fn meet(a: Point2, b: Point2, c: Point2, d: Point2) -> Point2 {
    let (o1, o2) = (orient(c, d, a), orient(c, d, b));
    let t = if (o1 - o2).abs() > 0.0 { o1 / (o1 - o2) } else { 0.5 };
    Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// The walk `pts` with each small loop cut out: where a segment crosses a
/// later one within `most` mm of walk, the points between are dropped and
/// the walk runs through the crossing (the local loop removal of
/// point-sequence offsets, Choi & Park 1999, Computer-Aided Design 31(12)).
/// The ends stay. A loop longer than `most` stays, and the band check reads
/// it.
pub(super) fn untangle(pts: Vec<Point2>, most: f64) -> Vec<Point2> {
    if pts.len() < 4 || !(most.is_finite() && most > 0.0) {
        return pts;
    }
    let n = pts.len();
    let mut out: Vec<Point2> = Vec::with_capacity(n);
    out.push(pts[0]);
    let mut i = 0;
    while i + 1 < n {
        let (a, b) = (*out.last().unwrap_or(&pts[i]), pts[i + 1]);
        let mut run = dist(a, b);
        let mut cut = None;
        for j in i + 2..n - 1 {
            if run > most {
                break;
            }
            if crosses(a, b, pts[j], pts[j + 1]) {
                cut = Some(j);
            }
            run += dist(pts[j], pts[j + 1]);
        }
        match cut {
            Some(j) => {
                out.push(meet(a, b, pts[j], pts[j + 1]));
                i = j;
            }
            None => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

/// Signed area of the triangle `a, b, c` (twice).
fn orient(a: Point2, b: Point2, c: Point2) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// True when the segments `a-b` and `c-d` cross at one point inside both
/// (a touch at an end or along a line is no crossing).
fn crosses(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    let (o1, o2, o3, o4) = (orient(a, b, c), orient(a, b, d), orient(c, d, a), orient(c, d, b));
    let eps = 1e-12;
    ((o1 > eps && o2 < -eps) || (o1 < -eps && o2 > eps)) && ((o3 > eps && o4 < -eps) || (o3 < -eps && o4 > eps))
}

/// Segments put on a square grid by their boxes, so that a crossing test
/// or a nearest-point query reads only the segments near the one asked
/// about.
struct SegGrid {
    segs: Vec<(Point2, Point2)>,
    cell: f64,
    buckets: HashMap<(i64, i64), Vec<usize>>,
    /// The key box of the buckets (`x0, x1, y0, y1`).
    keys: (i64, i64, i64, i64),
}

impl SegGrid {
    fn new(segs: &[(Point2, Point2)]) -> Self {
        let mean = segs.iter().map(|&(a, b)| dist(a, b)).sum::<f64>() / segs.len().max(1) as f64;
        let mut g = SegGrid { segs: segs.to_vec(), cell: (4.0 * mean).max(1e-3), buckets: HashMap::new(), keys: (0, 0, 0, 0) };
        let mut keys: Option<(i64, i64, i64, i64)> = None;
        for (i, &(a, b)) in segs.iter().enumerate() {
            for key in g.cells(a, b) {
                g.buckets.entry(key).or_default().push(i);
                keys = Some(keys.map_or((key.0, key.0, key.1, key.1), |(x0, x1, y0, y1)| (x0.min(key.0), x1.max(key.0), y0.min(key.1), y1.max(key.1))));
            }
        }
        g.keys = keys.unwrap_or_default();
        g
    }

    fn key(&self, v: f64) -> i64 {
        (v / self.cell).floor().clamp(-1e12, 1e12) as i64
    }

    /// The cells that the box of `a-b` touches; a segment past the cap
    /// reads each bucket.
    fn cells(&self, a: Point2, b: Point2) -> Vec<(i64, i64)> {
        let (x0, x1, y0, y1) = (self.key(a.x.min(b.x)), self.key(a.x.max(b.x)), self.key(a.y.min(b.y)), self.key(a.y.max(b.y)));
        if (x1 - x0 + 1).saturating_mul(y1 - y0 + 1) > 4096 {
            return self.buckets.keys().copied().collect();
        }
        (x0..=x1).flat_map(|x| (y0..=y1).map(move |y| (x, y))).collect()
    }

    fn crossed(&self, a: Point2, b: Point2) -> bool {
        self.cells(a, b).iter().filter_map(|c| self.buckets.get(c)).flatten().any(|&i| {
            let (c, d) = self.segs[i];
            crosses(a, b, c, d)
        })
    }
}

/// Even-odd test of `p` against the closed ring `pts`.
fn inside(p: Point2, pts: &[Point2]) -> bool {
    let n = pts.len();
    let mut c = false;
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y) {
            c = !c;
        }
    }
    c
}

/// True when the walk `rev` from a point of the ring `inner` to a point of
/// the ring `outer` (`inner` inside `outer`) stays in the band between
/// them: it crosses no segment of the two rings and not itself, and each
/// point between its two ends is inside `outer` and outside `inner` (a walk
/// through a ring vertex touches, and does not cross, the ring).
pub(super) fn stays_in_band(inner: &[Point2], outer: &[Point2], rev: &[Point2]) -> bool {
    if rev.len() < 2 {
        return false;
    }
    let mid = &rev[1..rev.len() - 1];
    if !mid.iter().all(|&p| inside(p, outer) && !inside(p, inner)) {
        return false;
    }
    let mut segs = Vec::new();
    for w in [inner, outer] {
        segs.extend((0..w.len()).map(|i| (w[i], w[(i + 1) % w.len()])));
    }
    let own: Vec<(Point2, Point2)> = rev.windows(2).map(|s| (s[0], s[1])).collect();
    let (walls, mine) = (SegGrid::new(&segs), SegGrid::new(&own));
    own.iter().all(|&(a, b)| !walls.crossed(a, b) && !mine.crossed(a, b))
}

#[cfg(test)]
#[path = "spiral_morph_tests.rs"]
mod tests;
