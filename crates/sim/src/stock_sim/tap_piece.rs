//! #10070: the piece of metal that a thread answers for. A thread excuses the
//! cut of its tap drill only in the piece that is its own.
//!
//! Provenance: our own reading of ISO 724 (basic minor diameter D1, major
//! diameter D) onto the outline of a drawn hole. No vendor material consulted.
//!
//! The cut is what the true drill, with its point, takes past a drawn wall by
//! more than the tolerance. A piece is wall of one body that goes on with no
//! step: a draft or a chamfer that starts at the wall is part of it. A gap, a
//! room, a step to a different size or a different body ends it. The steep
//! walls are asked first, and then the walls of each lean ([`leaning_cut`]).
//!
//! A piece is the thread's own ([`owns`]) when all three are true:
//! - **size**: its wall is drawn at the thread's D1, or its draft goes to D1
//!   (also under the tip of the drill);
//! - **turns**: the thread goes one pitch into the cut, or through all of a
//!   thinner one. A shorter thread is sufficient where the piece is the first
//!   metal that it meets ([`is_first`]);
//! - **narrow part**: where the wall stands inside D1, the thread is there.
//!
//! Limits: two plates of one body that touch are one piece. A flat or slanted
//! wall is also read along its nearest approach to the axis ([`outline`]).

use super::tap_bore::{SAME_FEATURE, ThreadWall, WALL_LEAN, steep_radii};
use crate::geometry::Triangle;

/// Two lines of an outline nearer than this are one line, mm.
const SAME_LINE: f64 = 1e-6;

/// The drill, as the cut past a wall is read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrillCut {
    /// Its true radius.
    pub r: f64,
    /// A wall that stands completely inside this radius is not asked: the
    /// drill less the thread's allowance cuts it too, and that verdict stands.
    pub reach: f64,
    /// The lowest its tip goes on the axis.
    pub tip: f64,
    /// The rise of its point per mm of radius (0 for a flat one).
    pub cot: f64,
    /// The cut that is let pass.
    pub tol: f64,
}

/// A straight line of a wall's outline about the axis, its low end first.
#[derive(Clone, Copy, Debug)]
struct Line {
    z: [f64; 2],
    r: [f64; 2],
    body: usize,
    /// It belongs to a steep wall that the drill can cut.
    wall: bool,
    /// The same for a wall of any lean.
    leaning: bool,
}

impl Line {
    /// Its radius at the height `z`, or at the end that is nearest to it.
    fn at(&self, z: f64) -> f64 {
        let s = ((z - self.z[0]) / (self.z[1] - self.z[0])).clamp(0.0, 1.0);
        self.r[0] + s * (self.r[1] - self.r[0])
    }

    /// The part of it where `f` of (z, r), linear along it, is over 0.
    fn over(self, f: impl Fn(f64, f64) -> f64) -> Option<Self> {
        let (low, high) = (f(self.z[0], self.r[0]), f(self.z[1], self.r[1]));
        if low > 0.0 && high > 0.0 {
            return Some(self);
        }
        if !(low > 0.0 || high > 0.0) {
            return None;
        }
        let z = self.z[0] + (self.z[1] - self.z[0]) * low / (low - high);
        let r = self.at(z);
        Some(if low > 0.0 { Self { z: [self.z[0], z], r: [self.r[0], r], ..self } } else { Self { z: [z, self.z[1]], r: [r, self.r[1]], ..self } })
    }

    /// Whether the two go on with no gap and no step of more than `step`.
    fn meets(&self, other: &Self, step: f64) -> bool {
        let (lo, hi) = (self.z[0].max(other.z[0]), self.z[1].min(other.z[1]));
        let z = 0.5 * (lo + hi);
        self.body == other.body && hi >= lo - SAME_FEATURE && (self.at(z) - other.at(z)).abs() <= step
    }

    /// The same for walls of any lean: they can also go apart from the point
    /// where they touch, as the rim of an oblique hole does from the wall.
    fn touches(&self, other: &Self, step: f64) -> bool {
        let (lo, hi) = (self.z[0].max(other.z[0]), self.z[1].min(other.z[1]));
        self.body == other.body && hi >= lo - SAME_FEATURE && [lo, 0.5 * (lo + hi), hi].iter().any(|z| (self.at(*z) - other.at(*z)).abs() <= step)
    }
}

/// How two lines go on as one wall: [`Line::meets`] or [`Line::touches`].
type Joins = fn(&Line, &Line, f64) -> bool;

/// Whether the drill cuts a piece of wall about the axis `at` that is the own
/// piece of none of `threads`. Each of `bodies` is a body of its own, and all
/// of them are asked together: a thread meets the metal of each.
#[must_use]
pub fn unthreaded_wall(bodies: &[&[Triangle]], at: [f64; 2], threads: &[ThreadWall], drill: DrillCut) -> bool {
    let step = threads.iter().map(|t| t.fit).fold(0.0, f64::max);
    let wide = threads.iter().map(|t| t.major).fold(drill.r, f64::max);
    let lines: Vec<Line> = bodies.iter().enumerate().flat_map(|(body, facets)| outline(facets, body, at, wide, drill.reach)).collect();
    steep_cut(&lines, threads, drill, step) || leaning_cut(&lines, threads, drill, step)
}

/// [`unthreaded_wall`] for the steep walls among `lines`.
fn steep_cut(lines: &[Line], threads: &[ThreadWall], drill: DrillCut, step: f64) -> bool {
    pieces(narrow(lines, |l| l.wall, drill), step, Line::meets).iter().any(|piece| {
        let cut = cut_of(piece, drill);
        let [lo, hi] = extent(&cut);
        hi - lo > SAME_FEATURE && !threads.iter().any(|t| owns(t, piece, &cut, &cut, lines, step, Line::meets))
    })
}

/// #10191: [`unthreaded_wall`] for the walls of each lean, the steep ones with
/// them. A neck between two cones is a wall that the drill cuts, and a chamfer
/// that starts at the wall of the thread is part of its piece. This question
/// only adds a refusal: what [`steep_cut`] holds stays held.
///
/// - The turns of the thread are read in the steep part of a piece, where it
///   has one: a thread that a mill cuts in the straight part of a thin ear
///   stops at the chamfers.
/// - Only the ring that the reduced drill leaves is asked. The point of a blind
///   hole goes on to the axis, and the verdict of the reduced drill reads it.
fn leaning_cut(lines: &[Line], threads: &[ThreadWall], drill: DrillCut, step: f64) -> bool {
    pieces(narrow(lines, |l| l.leaning, drill), step, Line::touches).iter().any(|piece| {
        let cut: Vec<Line> = cut_of(piece, drill).iter().filter_map(|l| l.over(|_, r| r - drill.reach)).collect();
        let steep: Vec<Line> = cut.iter().filter(|l| l.wall).copied().collect();
        let [lo, hi] = extent(&cut);
        let turned = if steep.is_empty() { &cut } else { &steep };
        hi - lo > SAME_FEATURE && !threads.iter().any(|t| owns(t, piece, &cut, turned, lines, step, Line::touches))
    })
}

/// The part of the `asked` lines that stands inside the drill.
fn narrow(lines: &[Line], asked: fn(&Line) -> bool, drill: DrillCut) -> Vec<Line> {
    lines.iter().filter(|l| asked(l)).filter_map(|l| l.over(|_, r| drill.r - drill.tol - r)).collect()
}

/// The part of `piece` that stands over the point of the drill.
fn cut_of(piece: &[Line], drill: DrillCut) -> Vec<Line> {
    piece.iter().filter_map(|l| l.over(|z, r| z - drill.cot * (r + drill.tol) - drill.tip - drill.tol)).collect()
}

/// Whether `piece`, which the drill cuts at `cut`, is the own piece of the
/// thread `t` (module doc), with the turns of it in `turned`. `lines` is the
/// outline of all bodies.
fn owns(t: &ThreadWall, piece: &[Line], cut: &[Line], turned: &[Line], lines: &[Line], step: f64, joins: Joins) -> bool {
    let at_d1 = piece.iter().any(|l| l.r[0].min(l.r[1]) <= t.r + t.fit) && piece.iter().any(|l| l.r[0].max(l.r[1]) >= t.r - t.fit);
    let [lo, hi] = extent(turned);
    let turns = t.thread[1].min(hi) - t.thread[0].max(lo);
    let inside = cut.iter().filter_map(|l| l.over(|_, r| t.r - t.fit - r));
    let bare = |l: Line| l.z[0] < t.thread[0] - SAME_FEATURE || l.z[1] > t.thread[1] + SAME_FEATURE;
    at_d1
        && (turns >= t.pitch.min(hi - lo) - SAME_FEATURE || (turns > SAME_FEATURE && is_first(t, piece, lines, step, joins)))
        && !inside.into_iter().any(bare)
}

/// Whether `piece` is the first metal that the thread `t` meets: over it, and
/// inside the height of the thread, no wall of a body stands inside the
/// thread's major radius. The funnel of this same hole, which only gets wider
/// from the piece up (a chamfer, a countersink), is no such wall.
fn is_first(t: &ThreadWall, piece: &[Line], lines: &[Line], step: f64, joins: Joins) -> bool {
    let top = extent(piece)[1] + SAME_FEATURE;
    let mut over: Vec<Line> = lines.iter().filter(|l| l.z[1] > top).copied().collect();
    let mut funnel = piece.to_vec();
    while let Some(from) = funnel.pop() {
        over.retain(|l| {
            let goes_on = l.r[1] >= l.r[0] - SAME_LINE && joins(l, &from, step);
            if goes_on {
                funnel.push(*l);
            }
            !goes_on
        });
    }
    let stands_in = |l: &Line| {
        let part = l.over(|z, _| z - top).and_then(|l| l.over(|z, _| t.thread[1] - z));
        part.is_some_and(|l| l.r[0].min(l.r[1]) < t.major - t.fit)
    };
    !over.iter().any(stands_in)
}

/// The lines of `facets` about the axis `at` that come nearer to it than
/// `wide`, each one time: the edges of each facet that is not level, split at
/// any nearer point on the edge, and the nearest-approach ridge across the
/// facet's interior so flat walls whose corners stand outside `wide` are read.
fn outline(facets: &[Triangle], body: usize, at: [f64; 2], wide: f64, reach: f64) -> Vec<Line> {
    let mut lines = Vec::new();
    for t in facets {
        let p = [t.a, t.b, t.c].map(|q| [q.x - at[0], q.y - at[1], q.z]);
        let (x_lo, x_hi) = (p[0][0].min(p[1][0]).min(p[2][0]), p[0][0].max(p[1][0]).max(p[2][0]));
        let (y_lo, y_hi) = (p[0][1].min(p[1][1]).min(p[2][1]), p[0][1].max(p[1][1]).max(p[2][1]));
        let (z_lo, z_hi) = (p[0][2].min(p[1][2]).min(p[2][2]), p[0][2].max(p[1][2]).max(p[2][2]));
        if x_lo >= wide || x_hi <= -wide || y_lo >= wide || y_hi <= -wide || z_hi - z_lo <= SAME_LINE {
            continue;
        }
        // The same radii without a limit of the lean: finite, and no sliver.
        let Some(r) = steep_radii(t, at[0], at[1], 1.0) else { continue };
        let leaning = r.iter().any(|r| *r > reach);
        let wall = leaning && steep_radii(t, at[0], at[1], WALL_LEAN).is_some();
        let any_near = r.iter().any(|r| *r < wide);
        for (i, k) in [(0, 1), (1, 2), (2, 0)] {
            let (i, k) = if p[i][2] <= p[k][2] { (i, k) } else { (k, i) };
            let dz = p[k][2] - p[i][2];
            if dz <= SAME_LINE {
                continue;
            }
            if r[i].min(r[k]) >= wide {
                let (dx, dy) = (p[k][0] - p[i][0], p[k][1] - p[i][1]);
                let len2 = dx * dx + dy * dy;
                let s = if len2 > SAME_LINE * SAME_LINE { -(p[i][0] * dx + p[i][1] * dy) / len2 } else { 0.0 };
                if s > 0.0 && s < 1.0 {
                    let r_mid = (p[i][0] + s * dx).hypot(p[i][1] + s * dy);
                    if r_mid < wide {
                        let z_mid = p[i][2] + s * dz;
                        if z_mid - p[i][2] > SAME_LINE {
                            lines.push(Line { z: [p[i][2], z_mid], r: [r[i], r_mid], body, wall, leaning });
                        }
                        if p[k][2] - z_mid > SAME_LINE {
                            lines.push(Line { z: [z_mid, p[k][2]], r: [r_mid, r[k]], body, wall, leaning });
                        }
                        continue;
                    }
                }
            }
            if any_near {
                lines.push(Line { z: [p[i][2], p[k][2]], r: [r[i], r[k]], body, wall, leaning });
            }
        }
        push_ridge(&mut lines, &p, body, wide, wall, leaning);
    }
    let key = |l: &Line| [l.z[0], l.z[1], l.r[0], l.r[1]].map(|v| (v / SAME_LINE).round());
    lines.sort_by(|a, b| {
        let (a, b) = ((key(a), (a.wall, a.leaning)), (key(b), (b.wall, b.leaning)));
        a.0.iter().zip(&b.0).map(|(a, b)| a.total_cmp(b)).find(|o| o.is_ne()).unwrap_or_else(|| a.1.cmp(&b.1))
    });
    lines.dedup_by(|a, b| key(a) == key(b) && (a.wall, a.leaning) == (b.wall, b.leaning));
    lines
}

/// The line along `p` where each horizontal slice of the triangle is nearest
/// to `(0, 0)` (in the plane's frame: `w = 0`), when it spans more than
/// [`SAME_LINE`] in Z and enters `wide`.
fn push_ridge(lines: &mut Vec<Line>, p: &[[f64; 3]; 3], body: usize, wide: f64, wall: bool, leaning: bool) {
    let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let n_xy = n[0].hypot(n[1]);
    if n_xy <= 1e-12 {
        return;
    }
    let (ux, uy) = (n[0] / n_xy, n[1] / n_xy);
    let d = n[0] * p[0][0] + n[1] * p[0][1] + n[2] * p[0][2];
    let w = p.map(|q| -uy * q[0] + ux * q[1]);
    let (mut z_lo, mut z_hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (i, k) in [(0, 1), (1, 2), (2, 0)] {
        if (w[i] <= 0.0 && w[k] >= 0.0) || (w[i] >= 0.0 && w[k] <= 0.0) {
            let dw = w[k] - w[i];
            if dw.abs() <= 1e-12 {
                if w[i].abs() <= 1e-12 {
                    (z_lo, z_hi) = (z_lo.min(p[i][2]).min(p[k][2]), z_hi.max(p[i][2]).max(p[k][2]));
                }
            } else {
                let z = p[i][2] + (-w[i] / dw) * (p[k][2] - p[i][2]);
                (z_lo, z_hi) = (z_lo.min(z), z_hi.max(z));
            }
        }
    }
    if z_hi - z_lo <= SAME_LINE {
        return;
    }
    let rho = |z: f64| (d - n[2] * z) / n_xy;
    let (r_lo, r_hi) = (rho(z_lo), rho(z_hi));
    let mut emit = |za: f64, zb: f64, ra: f64, rb: f64| {
        if zb - za > SAME_LINE && ra.min(rb) < wide {
            lines.push(Line { z: [za, zb], r: [ra, rb], body, wall, leaning });
        }
    };
    if (r_lo > 0.0 && r_hi < 0.0) || (r_lo < 0.0 && r_hi > 0.0) {
        let z0 = z_lo + (z_hi - z_lo) * r_lo / (r_lo - r_hi);
        emit(z_lo, z0, r_lo.abs(), 0.0);
        emit(z0, z_hi, 0.0, r_hi.abs());
    } else {
        emit(z_lo, z_hi, r_lo.abs(), r_hi.abs());
    }
}

/// `lines` in groups that go on with no gap and no step of more than `step`.
fn pieces(mut lines: Vec<Line>, step: f64, joins: Joins) -> Vec<Vec<Line>> {
    lines.sort_by(|a, b| a.z[0].total_cmp(&b.z[0]));
    // The group of each line, by the first line of the group.
    let mut group: Vec<usize> = (0..lines.len()).collect();
    fn first_of(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for (i, line) in lines.iter().enumerate() {
        for (k, next) in lines.iter().enumerate().skip(i + 1) {
            if next.z[0] > line.z[1] + SAME_FEATURE {
                break;
            }
            if joins(line, next, step) {
                let (a, b) = (first_of(&mut group, i), first_of(&mut group, k));
                group[a.max(b)] = a.min(b);
            }
        }
    }
    let mut out: Vec<Vec<Line>> = vec![Vec::new(); lines.len()];
    for (i, line) in lines.iter().enumerate() {
        out[first_of(&mut group, i)].push(*line);
    }
    out.retain(|piece| !piece.is_empty());
    out
}

/// The lowest and the highest Z of `lines`; an empty range for none.
fn extent(lines: &[Line]) -> [f64; 2] {
    lines.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], l| [lo.min(l.z[0]), hi.max(l.z[1])])
}

#[cfg(test)]
#[path = "tap_piece_tests.rs"]
mod tests;
