//! How the feeds of a finished path go down into the stock, so that two paths of one operation can be compared (#8273).
//!
//! A way down is a run of feeds straight down Z at one place, or a run of feeds that go down along a path. What counts is the stock that stands
//! there when the tool comes: the stock at the start of the operation, less what the earlier feeds of the path cut. It is read at points of the
//! tool's disc. Each feed cuts the full disc to the height of the tool, as a flat end does.
//!
//! The stock at the start is not always known, so a path is read with a bound of it ([`Bound`]). A path that must be shown to be good is read
//! with the most stock that can stand there, and the path that it is held against with the least.
//!
//! Provenance: first principles - a swept disc, and the height that it leaves. No vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::Columns;

/// Stock this near to the rim of the tool is not read, mm: a feed beside an earlier cut leaves the tolerance of its arcs there. A tool of less
/// than 0.8 mm leaves out a quarter of its radius.
const RIM: f64 = 0.1;
/// The distance between two points on one ring of the disc, mm.
const STEP: f64 = 0.4;
/// The chord tolerance that arcs are read with, mm.
const CHORD_TOL: f64 = 0.01;
/// Two readings this near are the same, mm.
const SAME: f64 = 0.01;

/// The stock when an operation starts.
#[derive(Clone, Copy)]
pub struct StartStock<'a> {
    /// The stock of the setup, before the program ahead. `None`: not stated.
    pub facets: Option<&'a [Triangle]>,
    /// What the program ahead leaves standing, read at the centre of each cell.
    pub left: Option<&'a Columns<'a>>,
    /// The same, and no part of a cell stands higher.
    pub sure: Option<&'a Columns<'a>>,
    /// `facets` less what the program ahead cut is the stock. `false` where something ahead cannot be read: then the least stock is none.
    pub known: bool,
}

/// Which stock a path is read with, where it is not known to the last mm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// The least stock that surely stands.
    Least,
    /// The most stock that can stand.
    Most,
}

impl StartStock<'_> {
    /// The top of the stock at each of `at`, all of them within one disc. Minus infinity is no stock.
    fn tops(&self, at: &[Point2], bound: Bound) -> Vec<f64> {
        let (none, all) = (vec![f64::NEG_INFINITY; at.len()], vec![f64::INFINITY; at.len()]);
        let Some(facets) = self.facets else { return if bound == Bound::Most { all } else { none } };
        if bound == Bound::Least && !self.known {
            return none;
        }
        // Past the grid nothing is read: the most is the stock itself, and the least is none.
        let (grid, around, past) = if bound == Bound::Most { (self.sure, 0, f64::INFINITY) } else { (self.left, 1, f64::NEG_INFINITY) };
        let cut = |q: &Point2| grid.map_or(f64::INFINITY, |d| cell_top(d, *q, around).unwrap_or(past));
        tops_of(facets, at).into_iter().zip(at).map(|(top, q)| top.min(cut(q))).collect()
    }
}

/// The highest point of `facets` over each of `at`.
fn tops_of(facets: &[Triangle], at: &[Point2]) -> Vec<f64> {
    let mut tops = vec![f64::NEG_INFINITY; at.len()];
    let span = |f: fn(&Point2) -> f64| at.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let (x, y) = (span(|q| q.x), span(|q| q.y));
    let off = |(lo, hi): (f64, f64), v: [f64; 3]| v.iter().all(|c| *c < lo) || v.iter().all(|c| *c > hi);
    for t in facets {
        if off(x, [t.a.x, t.b.x, t.c.x]) || off(y, [t.a.y, t.b.y, t.c.y]) {
            continue;
        }
        let (u, v) = ((t.b.x - t.a.x, t.b.y - t.a.y), (t.c.x - t.a.x, t.c.y - t.a.y));
        let area = u.0 * v.1 - u.1 * v.0;
        if area.abs() < 1e-12 {
            continue; // A wall.
        }
        for (q, top) in at.iter().zip(&mut tops) {
            let w = (q.x - t.a.x, q.y - t.a.y);
            let (s, r) = ((w.0 * v.1 - w.1 * v.0) / area, (u.0 * w.1 - u.1 * w.0) / area);
            if s >= -1e-9 && r >= -1e-9 && s + r <= 1.0 + 1e-9 {
                *top = top.max(t.a.z + (t.b.z - t.a.z) * s + (t.c.z - t.a.z) * r);
            }
        }
    }
    tops
}

/// The top of the cell of `d` at `q`, or the lowest one of the cells up to `around` cells from it. `None` past the grid.
fn cell_top(d: &Columns<'_>, q: Point2, around: usize) -> Option<f64> {
    let (cx, cy) = d.col(q)?;
    let near = |i: usize, n: usize| i.saturating_sub(around)..(i + around + 1).min(n);
    let cells = near(cy, d.ny()).flat_map(|iy| near(cx, d.nx()).map(move |ix| (ix, iy)));
    Some(cells.map(|(ix, iy)| d.top_at(ix, iy)).fold(f64::INFINITY, f64::min))
}

/// What a path does on its ways down. The depths are mm of stock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaysDown {
    /// The feeds that go down on a straight line with a run: the chords of an arc that has no standard plane, and ramps.
    pub chords: usize,
    /// The deepest stock under the tool on one straight way down.
    pub deepest: f64,
    /// The sum of that depth over all of them.
    pub total: f64,
    /// The same sum with the mean depth over the disc.
    pub bulk: f64,
    /// The stock under the tool on the ways down with a run: the mean depth over the disc, for each mm that the tool goes down, and the more the
    /// steeper it goes. An arc that starts straight down and one that starts flat are not the same.
    pub slopes: f64,
    /// The farthest that stock reaches in under the tool on one of them, from its rim. It is read on the rings of [`disc`].
    pub reach: f64,
}

fn is_down(m: &Move) -> bool {
    m.kind != MoveKind::Rapid && m.arc.is_none() && m.to.z < m.from.z - 1e-9
}

fn is_straight(m: &Move) -> bool {
    is_down(m) && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-6
}

impl WaysDown {
    /// Read `path`, cut with a tool of radius `tool_r`, in the `bound` of `stock`.
    #[must_use]
    pub fn read(path: &Toolpath, tool_r: f64, stock: &StartStock<'_>, bound: Bound) -> Self {
        let moves = &path.moves;
        let mut all = Self { chords: moves.iter().filter(|m| is_down(m) && !is_straight(m)).count(), ..Self::default() };
        let (disc, rim) = (disc(tool_r), tool_r);
        let under = |c: Point2, before: &[Move], floor: f64| {
            let at: Vec<Point2> = disc.iter().map(|(q, _)| Point2::new(c.x + q.x, c.y + q.y)).collect();
            stand(stock.tops(&at, bound), &at, before, tool_r, floor)
        };
        let goes_down = |m: &&Move| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9 && !is_straight(m);
        let mut k = 0;
        while k < moves.len() {
            let run = moves[k..].iter().take_while(goes_down).count();
            for (c, z, weight) in slices(&moves[k..k + run]) {
                all.slopes += weight * under(c, &moves[..k], z).iter().zip(&disc).map(|(top, q)| (top - z).clamp(0.0, 1e6) * q.1).sum::<f64>();
            }
            k += run.max(1);
        }
        let mut i = 0;
        while let Some(first) = moves.get(i) {
            let run = moves[i..].iter().take_while(|m| is_straight(m)).count();
            if let Some(last) = run.checked_sub(1).map(|k| &moves[i + k]) {
                let left = under(Point2::new(first.from.x, first.from.y), &moves[..i], last.to.z);
                let depths = left.iter().map(|z| (z.min(first.from.z) - last.to.z).max(0.0));
                let deepest = depths.clone().fold(0.0, f64::max);
                all.deepest = all.deepest.max(deepest);
                all.total += deepest;
                all.reach = depths.clone().zip(&disc).filter(|(d, _)| *d > SAME).map(|(_, q)| rim - q.0.x.hypot(q.0.y)).fold(all.reach, f64::max);
                all.bulk += depths.zip(&disc).map(|(d, q)| d * q.1).sum::<f64>();
            }
            i += run.max(1);
        }
        all
    }

    /// Fewer chords than `old`, and no other reading is worse. The stock beside a corner and beside a side is not the same to the last mm, so
    /// `slopes` can be 5 % more.
    #[must_use]
    pub fn is_better_than(&self, old: &Self) -> bool {
        let same = |new: f64, old: f64| new <= old + SAME;
        self.chords < old.chords && same(self.deepest, old.deepest) && same(self.total, old.total) && same(self.bulk, old.bulk) && same(self.reach, old.reach)
            && same(self.slopes, 1.05 * old.slopes)
    }
}

/// Eight places on a way down with a run, at the middle of equal steps of its height: where the tool is, its height, and the step by the part
/// of the move that goes down there.
fn slices(run: &[Move]) -> Vec<(Point2, f64, f64)> {
    const STEPS: usize = 8;
    let (Some(first), Some(last)) = (run.first(), run.last()) else { return Vec::new() };
    let step = (first.from.z - last.to.z) / STEPS as f64;
    let chords: Vec<(Point3, Point3)> = run.iter().flat_map(|m| m.segments3(CHORD_TOL)).collect();
    let at = |k: usize| {
        let z = first.from.z - step * (k as f64 + 0.5);
        let (a, b) = chords.iter().find(|(a, b)| a.z >= z && b.z <= z && b.z < a.z)?;
        let (t, long) = ((a.z - z) / (a.z - b.z), (b.x - a.x).hypot(b.y - a.y).hypot(a.z - b.z));
        Some((Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t), z, step * (a.z - b.z) / long))
    };
    (0..STEPS).filter_map(at).collect()
}

/// Points of the disc of a tool of radius `tool_r`, each with the part of the disc that it stands for. The rings stand 0.1 mm in from the rim,
/// then 0.2 mm, and so on, each time the double. The last one is the axis, and it comes first.
fn disc(tool_r: f64) -> Vec<(Point2, f64)> {
    let first = RIM.min(0.25 * tool_r);
    let mut radii: Vec<f64> = std::iter::successors(Some(first), |d| Some(2.0 * d)).map(|d| tool_r - d).take_while(|r| *r > 0.1 * tool_r).collect();
    radii.push(0.0);
    radii.reverse();
    // A ring stands for the disc from half the way to the ring inside of it to half the way to the next one.
    let edge = |k: usize| radii.get(k).map_or(tool_r, |r| 0.5 * (r + radii[k - 1]));
    let share = |k: usize| (edge(k + 1).powi(2) - if k == 0 { 0.0 } else { edge(k).powi(2) }) / tool_r.powi(2);
    let ring = |k: usize| {
        let r = radii[k];
        let n = (std::f64::consts::TAU * r / STEP).ceil().clamp(1.0, 256.0) as usize;
        let part = share(k) / n as f64;
        (0..n).map(move |i| { let a = std::f64::consts::TAU * i as f64 / n as f64; (Point2::new(r * a.cos(), r * a.sin()), part) })
    };
    (0..radii.len()).flat_map(ring).collect()
}

/// What stands at each of `at` after the feeds of `before`, where it stood to `tops`. Nothing under `floor` is of interest.
fn stand(mut tops: Vec<f64>, at: &[Point2], before: &[Move], tool_r: f64, floor: f64) -> Vec<f64> {
    let Some(c) = at.first() else { return tops };
    // The first point is the axis of the disc, so no feed past this distance reaches a point of it.
    let far = |a: f64, b: f64, c: f64| a.min(b) - c > 2.0 * tool_r || c - a.max(b) > 2.0 * tool_r;
    for m in before.iter().rev().filter(|m| m.kind != MoveKind::Rapid) {
        if tops.iter().all(|z| *z <= floor) {
            break;
        }
        // An arc of the plane stays within its circle. Each other move stays over its chord: an arc down turns by 90 degrees at most.
        let (x, y) = match m.arc {
            Some(arc) if arc.plane.is_xy() => {
                let r = (m.from.x - arc.center.x).hypot(m.from.y - arc.center.y) + CHORD_TOL;
                ((arc.center.x - r, arc.center.x + r), (arc.center.y - r, arc.center.y + r))
            }
            _ => ((m.from.x, m.to.x), (m.from.y, m.to.y)),
        };
        if far(x.0, x.1, c.x) || far(y.0, y.1, c.y) {
            continue;
        }
        for (a, b) in m.segments3(CHORD_TOL) {
            if !far(a.x, b.x, c.x) && !far(a.y, b.y, c.y) {
                for (top, q) in tops.iter_mut().zip(at).filter(|(z, _)| **z > floor) {
                    *top = top.min(lowest_over(a, b, *q, tool_r));
                }
            }
        }
    }
    tops
}

/// The lowest height of the tool on `a -> b` while its disc is over `q`. Infinite where it does not come there.
fn lowest_over(a: Point3, b: Point3, q: Point2, r: f64) -> f64 {
    let (dx, dy, fx, fy) = (b.x - a.x, b.y - a.y, a.x - q.x, a.y - q.y);
    let (l2, half, c) = (dx * dx + dy * dy, fx * dx + fy * dy, fx * fx + fy * fy - r * r);
    if l2 < 1e-18 {
        return if c <= 0.0 { a.z.min(b.z) } else { f64::INFINITY };
    }
    let root = half * half - l2 * c;
    if root < 0.0 {
        return f64::INFINITY;
    }
    let (t0, t1) = (((-half - root.sqrt()) / l2).max(0.0), ((-half + root.sqrt()) / l2).min(1.0));
    if t0 > t1 { f64::INFINITY } else { (a.z + (b.z - a.z) * t0).min(a.z + (b.z - a.z) * t1) }
}

#[cfg(test)]
mod tests;
