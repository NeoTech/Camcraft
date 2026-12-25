//! Law (d6)'s reading of the raw stock inside one grid cell (#9059) - our own use of the plan bound of [`super::super::traverse_solids`] (over a point where a closed solid stands higher than a floor, a facet of it stands higher than that floor); no vendor material consulted.
//!
//! A cell says "stock can stand here" for its whole square. The raw stock can
//! fill a part of that square only: its edge crosses the cell (the last row of
//! a grid goes past the block), or a step in it does. So each facet is cut to
//! the part of it over the band's bottom, and that part to the square of the
//! cell. A cell counts only where such a part is within the band's radius of
//! the trace, and the cuts of the path are read at points of that part: the
//! nearest one to the trace, and the two points that the law reads in a cell
//! with no known solid, where the part holds them.
//!
//! The parts of all facets together are the whole plan of the stock over the
//! band's bottom, so nothing that stands there is left out.

use super::super::laws::dist2_seg;
use super::super::traverse_solids::clip;
use super::{reached, Lattice, MAX_CELLS};

use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

/// The slack of "a point lies on this part", as a cross product in mm2: a
/// point on the edge that two facets share is on both of them.
const ON_EDGE: f64 = 1e-9;

/// The capsule of one band: its trace, its radius and the height over which
/// stock meets it.
pub(super) struct Sweep {
    pub trace: (Point2, Point2),
    pub r: f64,
    pub floor: f64,
}

/// Whether raw stock of `solid` (a closed shell) higher than the sweep's floor
/// meets the sweep in one of the cells `window` (`x0..x1`, `y0..y1`) of
/// `lattice`. `stands` answers for a cell what the program ahead left there,
/// `uncut` for a point whether this path left it. `None` when the facets cover
/// more than [`MAX_CELLS`] cells: the caller then reads the whole cells.
pub(super) fn meets_solid(
    solid: &[Triangle],
    lattice: &Lattice,
    window: [f64; 4],
    sweep: &Sweep,
    stands: impl Fn(usize, usize) -> bool,
    uncut: impl Fn(Point2) -> bool,
) -> Option<bool> {
    let Lattice { x0, y0, cell, .. } = *lattice;
    let mut work = 0.0;
    let mut parts = Vec::new();
    for t in solid {
        let part = clip(&[t.a, t.b, t.c], |p| p.z - sweep.floor);
        if part.is_empty() {
            continue;
        }
        let span = |v: fn(&Point3) -> f64, o: f64, first: f64, end: f64| {
            let (lo, hi) = part.iter().map(v).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
            (((lo - o) / cell).floor().max(first), (((hi - o) / cell).floor() + 1.0).min(end))
        };
        let (ix, iy) = (span(|p| p.x, x0, window[0], window[1]), span(|p| p.y, y0, window[2], window[3]));
        if ix.1 > ix.0 && iy.1 > iy.0 {
            work += (ix.1 - ix.0) * (iy.1 - iy.0);
            parts.push((part, ix.0 as usize..ix.1 as usize, iy.0 as usize..iy.1 as usize));
        }
    }
    if work > MAX_CELLS {
        return None;
    }
    let (a, b) = sweep.trace;
    let half = cell * 0.5;
    let near = sweep.r + cell; // farther from the centre, no point of a cell is in reach
    Some(parts.iter().any(|(part, xs, ys)| {
        ys.clone().any(|iy| {
            xs.clone().any(|ix| {
                let c = Point2::new(x0 + (ix as f64 + 0.5) * cell, y0 + (iy as f64 + 0.5) * cell);
                dist2_seg(c, a, b) <= near * near && stands(ix, iy) && uncut_part(&in_cell(part, c, half), (c, half), sweep, &uncut)
            })
        })
    }))
}

/// `part` cut to the square of the cell (centre `c`, half side `half`), in plan.
fn in_cell(part: &[Point3], c: Point2, half: f64) -> Vec<Point2> {
    let p = clip(part, |p| p.x - (c.x - half));
    let p = clip(&p, |p| c.x + half - p.x);
    let p = clip(&p, |p| p.y - (c.y - half));
    clip(&p, |p| c.y + half - p.y).iter().map(|p| Point2::new(p.x, p.y)).collect()
}

/// Whether `part` (one facet's part of a cell) comes within the band's radius
/// at a point that `uncut` holds for.
fn uncut_part(part: &[Point2], (c, half): (Point2, f64), sweep: &Sweep, uncut: &impl Fn(Point2) -> bool) -> bool {
    let ((a, b), r2) = (sweep.trace, sweep.r * sweep.r);
    let Some(q) = nearest_of(part, a, b).filter(|q| dist2_seg(*q, a, b) <= r2) else { return false };
    let centre = Some(c).filter(|c| dist2_seg(*c, a, b) <= r2);
    uncut(q) || [reached(c, half, (a, b), sweep.r), centre].into_iter().flatten().any(|p| holds(part, p) && uncut(p))
}

/// Whether the convex `part` holds `p`. A part with no area holds nothing: it
/// is a wall, and the top beside it answers for its points.
pub(super) fn holds(part: &[Point2], p: Point2) -> bool {
    let sides = || edges(part).map(|(u, v)| (v.x - u.x) * (p.y - u.y) - (v.y - u.y) * (p.x - u.x));
    let area: f64 = edges(part).map(|(u, v)| u.x * v.y - v.x * u.y).sum();
    area.abs() > ON_EDGE && (sides().all(|s| s >= -ON_EDGE) || sides().all(|s| s <= ON_EDGE))
}

/// The edges of a closed ring.
fn edges(ring: &[Point2]) -> impl Iterator<Item = (Point2, Point2)> + '_ {
    ring.iter().copied().zip(ring.iter().copied().cycle().skip(1))
}

/// A point of the convex `part` nearest to the segment `a`-`b`; `None` when
/// the part has none.
pub(super) fn nearest_of(part: &[Point2], a: Point2, b: Point2) -> Option<Point2> {
    // Where the two do not meet, the least distance is at an end of the
    // segment or at a corner of the part. Where they meet, an end is in the
    // part or the segment crosses an edge.
    let ends = [a, b].into_iter().filter(|e| holds(part, *e));
    let on_edges = edges(part).flat_map(|(u, v)| [Some(u), Some(super::nearest(a, u, v)), Some(super::nearest(b, u, v)), crossing((u, v), (a, b))]);
    ends.chain(on_edges.flatten()).min_by(|p, q| dist2_seg(*p, a, b).total_cmp(&dist2_seg(*q, a, b)))
}

/// Where the segments `u`-`v` and `a`-`b` cross; `None` for parallel ones,
/// whose nearest point is an end of one of them.
fn crossing((u, v): (Point2, Point2), (a, b): (Point2, Point2)) -> Option<Point2> {
    let (ex, ey, dx, dy) = (v.x - u.x, v.y - u.y, b.x - a.x, b.y - a.y);
    let det = ex * dy - ey * dx;
    let (wx, wy) = (a.x - u.x, a.y - u.y);
    let (s, t) = ((wx * dy - wy * dx) / det, (wx * ey - wy * ex) / det);
    let on = |v: f64| (0.0..=1.0).contains(&v); // false for a number that is none
    (on(s) && on(t)).then(|| Point2::new(u.x + ex * s, u.y + ey * s))
}
