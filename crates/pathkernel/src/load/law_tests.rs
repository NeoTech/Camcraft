//! Unit pins of the engagement law (#4555): a strip of stock narrower than
//! one cell never reads as no material because it falls between the cell
//! centres. The sliver that two cuts leave between their discs is not lost
//! either: the sub-cells keep it (#4615), also when it is narrower than one
//! sub-cell (#4636). One raster has a stated most memory (#4636).

use super::{MAX_CELLS, MAX_RASTER_BYTES, Stock, cos_sin, read};
use crate::guide::{Curve, Family};
use crate::load::StockRead;
use crate::{Loop, PlanePoint, Point2, Region};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let p = Point2::new;
    Region::new(vec![Loop::new(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]).unwrap()]).unwrap()
}

struct Shape(Region);

impl StockRead for Shape {
    fn material_at(&self, p: Point2) -> Option<bool> {
        Some(self.0.contains(p))
    }
    fn boundary(&self) -> Vec<&Loop> {
        self.0.loops().iter().collect()
    }
}

fn line(a: Point2, b: Point2) -> Curve {
    let pts = vec![PlanePoint::new(a, 0.0).unwrap(), PlanePoint::new(b, 0.0).unwrap()];
    Curve::new(pts, None, false, 0, Family::Row).unwrap()
}

/// The issue's case: 200 x 200 mm of cutter-centre area, a tool of radius
/// 0.04 mm (a cell of about 0.1 mm) and a strip of stock 0.08 mm wide, moved
/// across one cell in eight steps. A cut down the strip reads load at each
/// step: the cutter meets material across its diameter.
#[test]
fn a_strip_narrower_than_one_cell_reads_load_at_each_offset() {
    let (r, w) = (0.04, 0.08);
    let center = rect(0.0, 0.0, 200.0, 200.0);
    let h = Stock::new(&center, &Shape(rect(0.0, 0.0, 1.0, 1.0)), r).unwrap().cell_size();
    assert!(h > w, "the strip is narrower than one cell ({h})");
    for k in 0..8 {
        let x = 100.0 + f64::from(k) * h / 8.0;
        let stock = Stock::new(&center, &Shape(rect(x, -1.0, x + w, 201.0)), r).unwrap();
        let mid = x + w / 2.0;
        let reads = read(&stock, &[line(Point2::new(mid, 50.0), Point2::new(mid, 150.0))], r);
        assert!(!reads.is_empty());
        let zero = reads.iter().filter(|rd| rd.load.is_nan() || rd.load <= 0.0).count();
        assert_eq!(zero, 0, "offset {k} (x {x:.4}): {zero} of {} reads see no material", reads.len());
    }
}

/// Two cuts leave a sliver 0.03 mm wide between their discs (a cell is
/// 0.05 mm). The third cut runs down the sliver, moved across one cell in
/// eight steps: each read meets the sliver.
#[test]
fn a_sliver_left_between_two_cuts_reads_load_at_each_offset() {
    let stock = Stock::new(&rect(-5.0, -5.0, 15.0, 8.0), &Shape(rect(-10.0, -10.0, 20.0, 13.0)), 1.0).unwrap();
    let h = stock.cell_size();
    assert!(h > 0.03, "the sliver is narrower than one cell ({h})");
    third_cut_meets_the_sliver(&stock, 0.03, h);
}

/// The #4636 case: the sliver is half of one sub-cell wide (h / 16), so it
/// can fall between the sub-cell centres. It moves across one sub-cell in
/// eight steps: the third cut meets the sliver at each step.
#[test]
fn a_sliver_narrower_than_one_sub_cell_reads_load_at_each_offset() {
    let stock = Stock::new(&rect(-5.0, -5.0, 15.0, 8.0), &Shape(rect(-10.0, -10.0, 20.0, 13.0)), 1.0).unwrap();
    let s = stock.cell_size() / 8.0;
    third_cut_meets_the_sliver(&stock, s / 2.0, s);
}

/// Two cuts (r = 1) leave a sliver `g` wide between their discs, moved
/// across `span` in eight steps; each read of the third cut, down the
/// sliver, sees material.
fn third_cut_meets_the_sliver(stock: &Stock, g: f64, span: f64) {
    let r = 1.0;
    for k in 0..8 {
        let y0 = f64::from(k) * span / 8.0;
        let (a, b) = (y0, y0 + 2.0 * r + g);
        let mid = y0 + r + g / 2.0;
        let cuts = [
            line(Point2::new(0.0, a), Point2::new(10.0, a)),
            line(Point2::new(0.0, b), Point2::new(10.0, b)),
            line(Point2::new(0.0, mid), Point2::new(10.0, mid)),
        ];
        let reads = read(stock, &cuts, r);
        let third: Vec<_> = reads.iter().filter(|rd| rd.curve == 2).collect();
        assert!(!third.is_empty());
        let zero = third.iter().filter(|rd| rd.load.is_nan() || rd.load <= 0.0).count();
        assert_eq!(zero, 0, "offset {k} (y {y0:.4}): {zero} of {} reads see no sliver", third.len());
    }
}

/// The rotation table agrees with the platform's `cos` and `sin` to well
/// under one part in 10^12 at each whole degree (#4606: the table is the
/// same on each platform, `libm` is not).
#[test]
fn the_rotation_table_is_cos_and_sin_of_each_degree() {
    for deg in -180i32..=180 {
        let (c, s) = cos_sin(deg);
        let t = f64::from(deg).to_radians();
        assert!((c - t.cos()).abs() < 1e-12 && (s - t.sin()).abs() < 1e-12, "{deg}: {c} {s}");
    }
}

/// One cut across fresh stock clears its disc and no more: the sub-cells
/// at the rim of the disc keep the material just outside it. A sub-cell
/// that the rim cuts keeps its material (#4636), so the test inside is two
/// sub-cells in from the rim.
#[test]
fn one_cut_clears_its_disc_and_keeps_the_rim() {
    let r = 1.0;
    let center = rect(-5.0, -5.0, 15.0, 8.0);
    let stock = Stock::new(&center, &Shape(rect(-10.0, -10.0, 20.0, 13.0)), r).unwrap();
    let mut s = stock.clone();
    s.clear(Point2::new(5.0, 1.0), r);
    let e = s.cell_size() / 8.0;
    for deg in (0..360).step_by(7) {
        let (c, n) = cos_sin(deg - 180);
        assert!(!s.material(Point2::new(5.0 + c * (r - 2.0 * e), 1.0 + n * (r - 2.0 * e))), "inside at {deg}");
        assert!(s.material(Point2::new(5.0 + c * (r + e), 1.0 + n * (r + e))), "rim at {deg}");
    }
}

/// The clear by cell rows (whole cells and end masks) clears the same
/// sub-cells as a direct test of the four corners of each sub-cell against
/// the disc (#4636). A sub-cell with a corner on the circle (within 1e-9 mm,
/// as the corner (0.8, 0.6) of the disc at (0, 0)) can go either way: the
/// rounding decides it, and both are a clear of the closed disc.
#[test]
fn the_clear_by_rows_is_the_clear_of_each_sub_cell() {
    let r = 1.0;
    let center = rect(-5.0, -5.0, 15.0, 8.0);
    let stock = Stock::new(&center, &Shape(rect(-10.0, -10.0, 20.0, 13.0)), r).unwrap();
    let s = stock.cell_size() / 8.0;
    for (k, c) in [(0.0, 0.0), (0.013, 0.021), (3.3317, 1.07), (-6.9, 0.5), (14.2, 9.9)].into_iter().enumerate() {
        let c = Point2::new(c.0, c.1);
        let mut fast = stock.clone();
        fast.clear(c, r);
        let (mut cleared, mut ties) = (0, 0);
        for j in 0..stock.ny * 8 {
            for i in 0..stock.nx * 8 {
                let (x, y) = (stock.x0 + i as f64 * s, stock.y0 + j as f64 * s);
                let far = [x - c.x, x + s - c.x].iter().flat_map(|&dx| [y - c.y, y + s - c.y].map(|dy| (dx * dx + dy * dy).sqrt())).fold(0.0, f64::max);
                let (word, bit) = ((j / 8) * stock.nx + i / 8, (j % 8) * 8 + i % 8);
                let (was, now) = ((stock.cells[word] >> bit) & 1, (fast.cells[word] >> bit) & 1);
                if (far - r).abs() <= 1e-9 {
                    ties += 1;
                    continue;
                }
                let want = if far < r { 0 } else { was };
                cleared += usize::from(far < r);
                assert_eq!(now, want, "centre {k}: sub-cell ({i}, {j}), far corner {far}");
            }
        }
        assert!(cleared > 0 && ties <= 8, "centre {k}: {cleared} cleared, {ties} ties");
    }
}

struct Solid;

impl StockRead for Solid {
    fn material_at(&self, _: Point2) -> Option<bool> {
        Some(true)
    }
    fn boundary(&self) -> Vec<&Loop> {
        Vec::new()
    }
}

/// One raster holds at most `MAX_CELLS` words (32 MB), also for a long and
/// thin area, where the cells added at each side and the rounding up of the
/// counts made more than `MAX_CELLS` cells before (#4636).
#[test]
fn one_raster_holds_at_most_its_stated_memory() {
    assert_eq!(MAX_RASTER_BYTES, 32_000_000);
    assert_eq!(MAX_RASTER_BYTES as f64, MAX_CELLS * 8.0);
    for (w, t, r) in [(10_000.0, 10.0, 1.0), (2_000.0, 2_000.0, 1.0), (200.0, 200.0, 0.04), (5.0, 5.0, 1.0)] {
        let stock = Stock::new(&rect(0.0, 0.0, w, t), &Solid, r).unwrap();
        let bytes = stock.cells.len() * std::mem::size_of::<u64>();
        assert!(bytes <= MAX_RASTER_BYTES, "{w} x {t} (r {r}): {} cells, {bytes} bytes", stock.cells.len());
    }
}
