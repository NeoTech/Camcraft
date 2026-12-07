//! #4648 (review of PR #5237): the place gap of the move comparison as an
//! upper bound of the true gap. The moves of a piece are read as lines and
//! exact arcs, and the distance to them is exact. A bisection with the
//! Lipschitz bound (a distance changes at most as much as its point moves)
//! bounds the largest distance between two samples. So a reading within
//! `TOL` is a true gap within `TOL`: a chord or a vertex cannot hide a gap.
//! Provenance: our own design record (#4634, #4648); the Lipschitz bound of
//! a distance function, a standard result of analysis.

use std::f64::consts::TAU;

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geometry::Point3;
use camcraft_motion::pathkernel::Point2;

use super::kit_geo::{dist, seg_dist};
use super::move_compare::{TOL, cases, move_gap, read};

/// The read error (mm) that the bound can add to the true gap.
pub const EPS: f64 = TOL / 100.0;

/// One move of a piece in the plane: a line, or an arc about `c` of radius
/// `r` from the angle `a0` over `sweep` (radians, > 0 counter-clockwise).
#[derive(Clone, Copy, Debug)]
pub enum Elem {
    Line(Point2, Point2),
    Arc { c: Point2, r: f64, a0: f64, sweep: f64 },
}

impl Elem {
    pub fn of(m: &Move) -> Self {
        let (f, t) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let Some(a) = m.arc else { return Elem::Line(f, t) };
        let c = a.center;
        let a0 = (f.y - c.y).atan2(f.x - c.x);
        let mut sweep = (t.y - c.y).atan2(t.x - c.x) - a0;
        if a.ccw && sweep <= 0.0 {
            sweep += TAU;
        } else if !a.ccw && sweep >= 0.0 {
            sweep -= TAU;
        }
        Elem::Arc { c, r: dist(f, c), a0, sweep }
    }

    /// The point at the part `t` (0 to 1) of the move.
    pub fn at(&self, t: f64) -> Point2 {
        match *self {
            Elem::Line(a, b) => Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)),
            Elem::Arc { c, r, a0, sweep } => {
                let a = a0 + sweep * t;
                Point2::new(c.x + r * a.cos(), c.y + r * a.sin())
            }
        }
    }

    pub fn len(&self) -> f64 {
        match *self {
            Elem::Line(a, b) => dist(a, b),
            Elem::Arc { r, sweep, .. } => r * sweep.abs(),
        }
    }

    /// The exact distance of `p` to the move.
    fn dist(&self, p: Point2) -> f64 {
        match *self {
            Elem::Line(a, b) => seg_dist(p, a, b),
            Elem::Arc { c, r, a0, sweep } => {
                let d = dist(p, c);
                let off = (((p.y - c.y).atan2(p.x - c.x) - a0) * sweep.signum()).rem_euclid(TAU);
                if d > 0.0 && off <= sweep.abs() { (d - r).abs() } else { dist(p, self.at(0.0)).min(dist(p, self.at(1.0))) }
            }
        }
    }
}

/// An upper bound of the largest distance from a point of `a` to `b`, at
/// most `EPS` over the true value (infinite when `b` is empty).
fn reach(a: &[Elem], b: &[Elem]) -> f64 {
    let to_b = |p: Point2| b.iter().map(|e| e.dist(p)).fold(f64::INFINITY, f64::min);
    let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
    for e in a {
        let len = e.len();
        let (f0, f1) = (to_b(e.at(0.0)), to_b(e.at(1.0)));
        lo = lo.max(f0).max(f1);
        let mut todo = vec![(0.0, 1.0, f0, f1)];
        while let Some((t0, t1, f0, f1)) = todo.pop() {
            let ub = (f0 + f1 + len * (t1 - t0)) / 2.0;
            if ub.is_nan() || !ub.is_finite() {
                return f64::INFINITY;
            }
            if ub <= lo + EPS {
                hi = hi.max(ub);
                continue;
            }
            let tm = (t0 + t1) / 2.0;
            let fm = to_b(e.at(tm));
            lo = lo.max(fm);
            todo.push((t0, tm, f0, fm));
            todo.push((tm, t1, fm, f1));
        }
    }
    hi.max(lo)
}

/// The Hausdorff gap of the moves `a` and `b`: never under the true gap,
/// at most `EPS` over it.
pub fn place_gap(a: &[Elem], b: &[Elem]) -> f64 {
    reach(a, b).max(reach(b, a))
}

/// A ring of one arc (from x = `x` to x = -`x` over the top, about
/// (0, `cy`), off the centre lattice as the probe of the review) and two
/// lines below it; the true gap of two such rings is at the tops of their
/// arcs.
fn ring(x: f64, cy: f64) -> (Toolpath, f64) {
    let p = |px: f64, py: f64| Point3::new(px, py, -1.0);
    let feed = |a: Point3, b: Point3| Move::new(MoveKind::Feed, a, b, Some(1000.0));
    let mut arc = feed(p(x, 0.0), p(-x, 0.0)).with_arc(Point2::new(0.0, cy), true);
    if let Some(a) = arc.arc.as_mut() {
        a.center = Point2::new(0.0, cy);
    }
    let moves = vec![arc, feed(p(-x, 0.0), p(0.0, -0.1)), feed(p(0.0, -0.1), p(x, 0.0))];
    (Toolpath { moves, ..Toolpath::default() }, cy + x.hypot(cy))
}

/// The review probe of PR #5237: two arcs of one 0.066 mm half chord, apart
/// by 0.0101 mm at their tops, just over `TOL`. A reader of chord points
/// and vertices read 0.009968 mm, within `TOL`.
#[test]
fn a_gap_between_the_chord_points_breaks_the_move_comparison() {
    let ((old, top_a), (new, top_b)) = (ring(0.066, -0.0121), ring(0.066, -0.000906));
    let gap = top_b - top_a;
    assert!(gap > TOL, "the probe is over TOL: {gap}");
    let (g, at) = move_gap(&old, &new);
    assert!(g >= gap && g <= gap + EPS, "read {g} at {at}, true gap {gap}");
}

/// The same probe within `TOL` holds, and its reading is not under the gap
/// at the tops.
#[test]
fn a_gap_within_tol_between_two_arcs_holds() {
    let ((old, top_a), (new, top_b)) = (ring(0.066, -0.0121), ring(0.066, -0.0021));
    let gap = top_b - top_a;
    let (g, at) = move_gap(&old, &new);
    assert!(gap < TOL - EPS && g >= gap && g <= TOL, "read {g} at {at}, gap at the tops {gap}");
}

/// The island pocket with Auto: the two sides have the same ring set.
pub fn island_auto(n: &str) -> bool {
    n.starts_with("pocket with an island") && n.ends_with(" Auto")
}

/// #4648, the place gap: the kernel cuts the ring round the island as two
/// arcs, the old planner as one arc and fine chords. Each is within `TOL`
/// of the circle; a reader with 10-degree chords read 0.0456 mm there.
#[test]
fn the_kernel_island_pocket_with_auto_cuts_the_moves_of_the_old_planner() {
    let c = cases(island_auto);
    assert_eq!(c.len(), 2, "Waterline and OffsetRings");
    let bad = read(c);
    assert!(bad.is_empty(), "the kernel's moves differ from the old planner's:\n{}", bad.join("\n"));
}
