//! A uniform-grid broad phase over segments (#5980). The waterline chain
//! asks whether a join chord properly crosses any ring of the level, and
//! the arc law (`arc_cross`) whether a fitted arc's chords cross another
//! feed. Testing every segment made a waterline level quadratic in its
//! ring count, and binning a segment by its bounding box put each long
//! diagonal ring edge in a whole rectangle of cells (a 0.4 um load step on
//! a 40 mm pocket: about 10^4 rings, 12 s). Here a segment is binned
//! column by column. The grid only prunes: each candidate it hands back is
//! judged by the caller's own predicate, and two segments that cross
//! always share a cell, so the answer is the one the full scan gives.
//!
//! Provenance: the uniform-grid broad phase (Franklin 1989, Auto-Carto 9)
//! with column-wise segment rasterization; clean-room, no vendor material
//! consulted.

use crate::geo2d::Point2;

use super::waterscan::chord_crosses_path;

/// Cells per axis at most.
pub(super) const MAX_SIDE: f64 = 1024.0;

/// A uniform grid of square cells over a box.
pub(super) struct Cells {
    lo: Point2,
    cell: f64,
    nx: usize,
    ny: usize,
    /// Columns are exact enough to bin by: the cells are not so small
    /// against the coordinates that rounding moves a point out of its
    /// cell's neighbourhood. Otherwise a segment takes its whole box.
    cols: bool,
}

impl Cells {
    /// The grid from `lo` over `w` x `h` (both positive) at `cell` (positive).
    pub(super) fn new(lo: Point2, w: f64, h: f64, cell: f64) -> Self {
        let (nx, ny) = ((w / cell).floor() as usize + 1, (h / cell).floor() as usize + 1);
        let size = lo.x.abs().max(lo.y.abs()).max((lo.x + w).abs()).max((lo.y + h).abs());
        Cells { lo, cell, nx, ny, cols: cell > size * 1e-9 }
    }

    pub(super) fn len(&self) -> usize {
        self.nx.saturating_mul(self.ny)
    }

    fn ix(&self, x: f64) -> usize {
        (((x - self.lo.x) / self.cell).floor().max(0.0) as usize).min(self.nx - 1)
    }

    fn iy(&self, y: f64) -> usize {
        (((y - self.lo.y) / self.cell).floor().max(0.0) as usize).min(self.ny - 1)
    }

    /// Every cell (row-major index) the segment `a b` may pass: a
    /// superset of the cells it touches, never a subset. A short segment
    /// takes the cells of its box (exact: a point of the segment is in its
    /// box). A long one goes column by column, each column's Y range read
    /// off the line and padded by one cell against rounding.
    pub(super) fn cover(&self, a: Point2, b: Point2, mut f: impl FnMut(usize)) {
        let (xmin, xmax) = (a.x.min(b.x), a.x.max(b.x));
        let (ymin, ymax) = (a.y.min(b.y), a.y.max(b.y));
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let boxed = !self.cols || dx.abs() < 4.0 * self.cell;
        for cx in self.ix(xmin)..=self.ix(xmax) {
            let (r0, r1) = if boxed {
                (self.iy(ymin), self.iy(ymax))
            } else {
                let col = self.lo.x + cx as f64 * self.cell;
                let at = |x: f64| (a.y + (x - a.x) / dx * dy).clamp(ymin, ymax);
                let (ya, yb) = (at(xmin.max(col)), at(xmax.min(col + self.cell)));
                (self.iy(ya.min(yb)).saturating_sub(1), (self.iy(ya.max(yb)) + 1).min(self.ny - 1))
            };
            for cy in r0..=r1 {
                f(cy * self.nx + cx);
            }
        }
    }
}

/// The segments of a ring family, binned by the cells they pass.
pub(super) struct SegGrid {
    grid: Cells,
    /// Per cell: (loop index, segment index) of every segment passing it.
    cells: Vec<Vec<(usize, usize)>>,
}

impl SegGrid {
    /// The grid over every closed ring of `loops` (a ring of `n >= 2`
    /// points has `n` segments, the last one closing it). `None` for a
    /// non-finite point or no segment; the caller then scans every ring.
    pub(super) fn new(loops: &[(u32, Vec<Point2>)]) -> Option<Self> {
        let (mut lo, mut hi) = (Point2::new(f64::INFINITY, f64::INFINITY), Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
        let mut segs = 0usize;
        for (_, l) in loops.iter().filter(|(_, l)| l.len() >= 2) {
            segs = segs.saturating_add(l.len());
            for p in l {
                if !(p.x.is_finite() && p.y.is_finite()) {
                    return None;
                }
                lo = Point2::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = Point2::new(hi.x.max(p.x), hi.y.max(p.y));
            }
        }
        if segs == 0 {
            return None;
        }
        let (w, h) = ((hi.x - lo.x).max(1e-9), (hi.y - lo.y).max(1e-9));
        let cell = ((w * h / segs as f64).sqrt() * 2.0).max(w / MAX_SIDE).max(h / MAX_SIDE);
        let grid = Cells::new(lo, w, h, cell);
        let mut cells = vec![Vec::new(); grid.len()];
        for (li, (_, l)) in loops.iter().enumerate().filter(|(_, (_, l))| l.len() >= 2) {
            for si in 0..l.len() {
                grid.cover(l[si], l[(si + 1) % l.len()], |k| {
                    if let Some(v) = cells.get_mut(k) {
                        v.push((li, si));
                    }
                });
            }
        }
        Some(SegGrid { grid, cells })
    }

    /// Does the chord `a b` properly cross any ring segment? The same
    /// answer as `chord_crosses_path` over every ring of `loops`, closed.
    pub(super) fn crosses(&self, loops: &[(u32, Vec<Point2>)], a: Point2, b: Point2) -> bool {
        let mut found = false;
        self.grid.cover(a, b, |k| {
            if found {
                return;
            }
            for &(li, si) in self.cells.get(k).map(Vec::as_slice).unwrap_or(&[]) {
                let Some(l) = loops.get(li).map(|(_, l)| l) else { continue };
                let (Some(&c), Some(&d)) = (l.get(si), l.get((si + 1) % l.len())) else { continue };
                if chord_crosses_path(a, b, &[c, d], false) {
                    found = true;
                    return;
                }
            }
        });
        found
    }

    /// An empty set of open chords binned on this grid's cells.
    pub(super) fn chords(&self) -> ChordBins<'_> {
        ChordBins { grid: &self.grid, cells: vec![Vec::new(); self.grid.len()], touched: Vec::new(), chords: Vec::new() }
    }
}

/// The join chords of one chain, binned on a [`SegGrid`]'s cells: the
/// chain asks whether a new chord properly crosses one of its own.
pub(super) struct ChordBins<'g> {
    grid: &'g Cells,
    cells: Vec<Vec<usize>>,
    /// The cells that hold a chord (cleared without a full sweep).
    touched: Vec<usize>,
    chords: Vec<(Point2, Point2)>,
}

impl ChordBins<'_> {
    pub(super) fn push(&mut self, a: Point2, b: Point2) {
        let i = self.chords.len();
        self.chords.push((a, b));
        let (cells, touched) = (&mut self.cells, &mut self.touched);
        self.grid.cover(a, b, |k| {
            if let Some(v) = cells.get_mut(k) {
                if v.is_empty() {
                    touched.push(k);
                }
                v.push(i);
            }
        });
    }

    /// Does `a b` properly cross a chord of the set? The answer of
    /// `chord_crosses_path` against each one.
    pub(super) fn crosses(&self, a: Point2, b: Point2) -> bool {
        let mut found = false;
        self.grid.cover(a, b, |k| {
            if found {
                return;
            }
            found = self.cells.get(k).map(Vec::as_slice).unwrap_or(&[]).iter().any(|&i| {
                self.chords.get(i).is_some_and(|&(c, d)| chord_crosses_path(a, b, &[c, d], false))
            });
        });
        found
    }

    pub(super) fn clear(&mut self) {
        for k in self.touched.drain(..) {
            if let Some(v) = self.cells.get_mut(k) {
                v.clear();
            }
        }
        self.chords.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::SegGrid;
    use crate::geo2d::{Loop, Point2, Region};
    use crate::machining2d::waterscan::{SEG_TESTS, chord_crosses_path, waterline_passes};

    /// Sixty skew quadrilaterals (long diagonal-free edges and short
    /// ones, so both the boxed and the column cover run) and a triangle.
    fn family() -> Vec<(u32, Vec<Point2>)> {
        let mut loops: Vec<(u32, Vec<Point2>)> = (0..60)
            .map(|k| {
                let r = 10.0 - f64::from(k) * 0.16;
                (k, vec![Point2::new(-r, -r), Point2::new(r, -r * 0.9), Point2::new(r * 1.1, r), Point2::new(-r * 0.8, r * 0.7)])
            })
            .collect();
        loops.push((60, vec![Point2::new(-0.3, 0.01), Point2::new(0.29, -0.13), Point2::new(0.02, 0.33)]));
        loops
    }

    /// The grid gives the full scan's answer on every chord between the
    /// points of the family, and the chord bins the answer of a scan of
    /// every chord pushed.
    #[test]
    fn the_grid_answers_as_the_full_scan() {
        let loops = family();
        let Some(grid) = SegGrid::new(&loops) else { panic!("grid") };
        let pts: Vec<Point2> = loops.iter().flat_map(|(_, l)| l.iter().copied()).collect();
        let pushed: Vec<(Point2, Point2)> = pts.iter().zip(pts.iter().skip(7)).map(|(&a, &b)| (a, b)).collect();
        let mut bins = grid.chords();
        bins.push(pts[0], pts[1]);
        bins.clear();
        assert!(!bins.crosses(pts[1], pts[0]) && !bins.crosses(Point2::new(-20.0, 0.0), Point2::new(20.0, 0.0)), "cleared");
        for &(a, b) in &pushed {
            bins.push(a, b);
        }
        let (mut crossing, mut over_chords) = (0, 0);
        for &a in &pts {
            for &b in &pts {
                let full = loops.iter().any(|(_, l)| chord_crosses_path(a, b, l, true));
                assert_eq!(grid.crosses(&loops, a, b), full, "chord {a:?} -> {b:?}");
                crossing += usize::from(full);
                let chords = pushed.iter().any(|&(c, d)| chord_crosses_path(a, b, &[c, d], false));
                assert_eq!(bins.crosses(a, b), chords, "chord {a:?} -> {b:?} against the bins");
                over_chords += usize::from(chords);
            }
        }
        assert!(crossing > 1000 && over_chords > 1000, "the case has crossings to find: {crossing} {over_chords}");
    }

    /// #5980: a dense ring family (a 0.02 mm step over the 40 mm pocket of
    /// the fuzz case, about 600 rings) chains in work near linear in its
    /// segments. The scan of every ring for each join judged about rings
    /// x segments (here some 600 per segment); the grid judges a few.
    #[test]
    fn a_dense_ring_family_chains_in_near_linear_work() {
        let pts = [(-1.75, -1.0), (-2.0, 16.75), (-6.75, 25.0), (-15.25, -19.5), (10.75, -22.0)];
        let Ok(l) = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()) else { panic!("loop") };
        let Ok(center) = Region::union_all(vec![l]).and_then(|r| r.offset(-0.05)) else { panic!("center") };
        SEG_TESTS.with(|c| c.set(0));
        let Ok(passes) = waterline_passes(&center, 0.02, false) else { panic!("passes") };
        let tests = SEG_TESTS.with(std::cell::Cell::get);
        let segs: usize = passes.iter().map(Vec::len).sum();
        assert!(segs > 3000, "a dense family: {segs} segments");
        assert!(tests < 40 * segs, "{tests} segment tests for {segs} segments");
    }

    #[test]
    fn no_grid_for_a_non_finite_point() {
        let loops = vec![(0, vec![Point2::new(0.0, 0.0), Point2::new(f64::NAN, 1.0)])];
        assert!(SegGrid::new(&loops).is_none());
    }
}
