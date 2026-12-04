//! The walk of the Offset rings spiral (#3933, #4714): the tree of the
//! levels of the cutter-centre area, and the walk that cuts each chain of
//! nested levels as one curve, the core level as one lap and then one
//! revolution from each level into the next one out; the seams are set
//! from the wall ring down, so that each revolution leaves and arrives one
//! level step apart.
//! Provenance: contour-parallel offsets as a tree of nested loops (Held,
//! "On the Computational Geometry of Pocket Machining", LNCS 500, 1991);
//! consecutive offsets blended into one spiral (Held & Spielberger 2009,
//! Computer-Aided Design 41(7)). The seam rule and the guards are ours. No
//! vendor material consulted.

use super::rings::geo;
use super::spiral::{NOT_NESTED, NOT_ONE_AREA, TOO_DEEP};
use super::spiral_morph::{Band, densify, lap_from, nearest, revolution_through, stays_in_band};
use crate::verdict::Refusal;
use crate::{Point2, Region};

/// A loop of a revolution at most this many edge splits round (the load
/// width) is cut out of it (#4714).
const LOOP_PER_FINE: f64 = 4.0;
/// The most nested branch points of the level tree.
const MAX_BRANCH: usize = 64;

/// One level loop of the tree: its level index, points (open, in the cut
/// direction) and the loops of the next level inside it.
pub(super) struct Node {
    pub(super) level: usize,
    pub(super) pts: Vec<Point2>,
    pub(super) children: Vec<usize>,
}

/// One curve of the spiral plan: its points, its first lap (the core, cut
/// where no pass is beside it yet), and the level index of the core.
pub(super) struct Piece {
    pub(super) pts: Vec<Point2>,
    pub(super) core: Vec<Point2>,
    pub(super) k: u32,
}

pub(super) fn signed(pts: &[Point2]) -> f64 {
    let n = pts.len();
    (0..n).map(|i| pts[i].x * pts[(i + 1) % n].y - pts[(i + 1) % n].x * pts[i].y).sum::<f64>() / 2.0
}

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

/// The tree of levels: node 0 is the wall ring; each loop of each deeper
/// level hangs under the loop of the level before that holds it.
pub(super) fn tree(center: &Region, depths: &[f64], wall: Vec<Point2>, fine: f64) -> Result<Result<Vec<Node>, &'static str>, Refusal> {
    let ccw = signed(&wall) > 0.0;
    let mut nodes = vec![Node { level: 0, pts: wall, children: Vec::new() }];
    let mut prev: Vec<usize> = vec![0];
    for (i, d) in depths.iter().enumerate().skip(1) {
        let mut here = Vec::new();
        for l in geo(center.offset(-d))?.loops() {
            if l.area() <= 0.0 {
                return Ok(Err(NOT_ONE_AREA));
            }
            let mut pts = densify(l.points(), fine);
            if !ccw {
                pts.reverse();
            }
            let Some(&first) = pts.first() else { continue };
            let Some(&parent) = prev.iter().find(|&&j| inside(first, &nodes[j].pts)) else { return Ok(Err(NOT_NESTED)) };
            let id = nodes.len();
            nodes[parent].children.push(id);
            here.push(id);
            nodes.push(Node { level: i, pts, children: Vec::new() });
        }
        prev = here;
    }
    Ok(Ok(nodes))
}

/// The walk state: the pieces made, and the current piece.
pub(super) struct Walk {
    pub(super) fine: f64,
    /// The offsets between the levels (none in a unit test of the walk).
    pub(super) band: Option<Band>,
    /// A refusal of the offsets between two levels.
    pub(super) refused: Option<Refusal>,
    /// Where the spiral breaks: a revolution that cannot stay in its band.
    pub(super) breaks: Vec<Point2>,
    pub(super) done: Vec<Piece>,
    pub(super) cur: Vec<Point2>,
    pub(super) core: Vec<Point2>,
    pub(super) k: u32,
    pub(super) at: Option<Point2>,
}

impl Walk {
    /// Ends the current piece.
    pub(super) fn cut(&mut self) {
        if self.cur.len() >= 2 {
            let (pts, core) = (std::mem::take(&mut self.cur), std::mem::take(&mut self.core));
            self.done.push(Piece { pts, core, k: self.k });
        }
        self.cur.clear();
        self.core.clear();
    }

    /// The closed walk of `a` from `k`, then the offsets between the levels
    /// `inner` and `outer`.
    fn levels(&mut self, a: &[Point2], k: usize, (inner, outer): (usize, usize)) -> Vec<Vec<Point2>> {
        let mut out = vec![lap_from(a, k)];
        let Some(a0) = a.get(k).copied() else { return out };
        match self.band.as_ref().map(|b| b.between(inner, outer, a0)) {
            Some(Ok(more)) => out.extend(more),
            Some(Err(e)) => self.refused = Some(e),
            None => {}
        }
        out
    }

    /// Starts a piece with a whole lap of `ring` from its vertex `k`.
    fn start_at(&mut self, ring: &[Point2], k: usize, level: usize) -> usize {
        self.cut();
        self.cur = lap_from(ring, k);
        self.core = self.cur.clone();
        self.k = u32::try_from(level).unwrap_or(u32::MAX);
        self.at = self.cur.last().copied();
        k
    }

    fn push(&mut self, pts: &[Point2]) {
        for &p in pts {
            if self.cur.last().is_none_or(|l| (l.x - p.x).hypot(l.y - p.y) > 1e-6) {
                self.cur.push(p);
            }
        }
        self.at = self.cur.last().copied();
    }
}

/// Cuts the chain whose outermost node is `top`: first the subtrees below
/// its deepest node, then the chain as one spiral. For the root (the wall
/// ring) it returns the wall vertex where the wall ring starts: the spiral's
/// end when the last revolution reaches the wall.
pub(super) fn chain(nodes: &[Node], top: usize, w: &mut Walk, depth: usize) -> Result<usize, &'static str> {
    if depth > MAX_BRANCH {
        return Err(TOO_DEEP);
    }
    let mut path = vec![top];
    let mut n = top;
    while let [only] = nodes[n].children.as_slice() {
        n = *only;
        path.push(n);
    }
    for &c in &nodes[n].children {
        chain(nodes, c, w, depth + 1)?;
    }
    if path.len() == 1 && top == 0 {
        // The wall ring alone: it is cut last, from where the tool stands.
        w.cut();
        return Ok(w.at.map_or(0, |p| nearest(&nodes[0].pts, p)));
    }
    // The seams are set from the top down (#4714): the wall ring's seam is
    // a vertex of its own, and each level's seam is its vertex nearest the
    // seam of the level outside it, so each revolution leaves and arrives
    // one level step apart. `path` runs from the top down: the spiral runs
    // from the bottom up.
    let mut seams = seams_down(nodes, &path, w.at);
    path.reverse();
    seams.reverse();
    let mut cur = path[0];
    let mut k = w.start_at(&nodes[cur].pts, seams[0], nodes[cur].level);
    let mut walked = true;
    for (i, &next) in path.iter().enumerate().skip(1) {
        let (a, b) = (&nodes[cur].pts, &nodes[next].pts);
        let Some(&ak) = a.get(k) else { return Err(NOT_NESTED) };
        let kb = seams[i];
        // The wall ring keeps the guide's points: the revolution onto it
        // reads it split as finely as the levels, from its seam.
        let to = if next == 0 { lap_from(&densify(&lap_from(b, kb)[..b.len()], w.fine), 0) } else { lap_from(b, kb) };
        let levels = w.levels(a, k, (nodes[cur].level, nodes[next].level));
        let rev = revolution_through(&levels, &to, LOOP_PER_FINE * w.fine);
        if rev.first().is_some_and(|p| (p.x - ak.x).hypot(p.y - ak.y) <= 1e-9) && stays_in_band(a, b, &rev) {
            w.push(&rev);
            (cur, k, walked) = (next, kb, false);
            continue;
        }
        // No revolution stays in the band: the ring is finished whole, and
        // the next ring starts a curve of its own (the link stage proves the
        // hop).
        if !walked {
            w.push(&lap_from(a, k));
        }
        w.breaks.push(ak);
        w.cut();
        if next == 0 {
            return Ok(kb);
        }
        k = w.start_at(b, kb, nodes[next].level);
        (cur, walked) = (next, true);
    }
    if top == 0 {
        // The spiral stands on the wall seam: the wall ring is the next curve.
        w.cut();
        return Ok(k);
    }
    if !walked {
        w.push(&lap_from(&nodes[cur].pts, k));
    }
    Ok(k)
}

/// The seams of the chain `path` (from the top down): the top's seam is
/// the wall vertex nearest the level inside it (the root), or the vertex
/// nearest the tool at `at`; each deeper seam is the vertex nearest the
/// seam above it.
fn seams_down(nodes: &[Node], path: &[usize], at: Option<Point2>) -> Vec<usize> {
    let mut out = Vec::with_capacity(path.len());
    let top = &nodes[path[0]].pts;
    let first = match (path[0], path.get(1)) {
        (0, Some(&inner)) => {
            let ring = lap_from(&nodes[inner].pts, 0);
            (0..top.len()).min_by(|&i, &j| ring_dist(&ring, top[i]).total_cmp(&ring_dist(&ring, top[j]))).unwrap_or(0)
        }
        _ => at.map_or(0, |p| nearest(top, p)),
    };
    out.push(first);
    for win in path.windows(2) {
        let (up, down) = (&nodes[win[0]].pts, &nodes[win[1]].pts);
        let seam = out.last().and_then(|&k| up.get(k)).map_or(0, |&p| nearest(down, p));
        out.push(seam);
    }
    out
}

/// The distance from `p` to the closed walk `ring`.
fn ring_dist(ring: &[Point2], p: Point2) -> f64 {
    ring.windows(2).map(|s| crate::seg_dist(p, s[0], s[1])).fold(f64::INFINITY, f64::min)
}

