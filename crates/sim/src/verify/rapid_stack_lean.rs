//! Law (d7), the shank and the holder on a leaning rapid (#9056) - our own reading of the shop rule "the whole tool, not the tip, must clear the work on a rapid" (machine-tool handbooks) on the verifier's rest model and the tilted band of [`super::tilt_band`]; no vendor material consulted.
//!
//! Law (d) stands down where the tip is at or over the stock top. That is
//! exact for an upright tool. A leaning tool carries its holder beside the
//! tip, and the rim of the holder stands under the tip's own height. This law
//! reads each shank and holder band of a leaning rapid, at each pose that the
//! rapid holds ([`super::midpose`]), whatever the height of the tip.
//!
//! The rapid is read at poses no more than [`STEP`] of travel apart at the far
//! end of the stack, both ends included. At each point of a lattice the law
//! keeps the lowest height at which a band stands ([`tilt_band::line_meets`],
//! the exact capped cylinder), and it reads the lowest point of each band's rim
//! at its own place, because that corner falls between the points. The rapid is named when stock stands over that
//! height: the lower of what the program ahead left (else the raw solid) and
//! what the cuts of this path before the rapid left, as law (d6) reads them
//! ([`super::rapid_stack`]).
//!
//! Air under an overhang of the part: a point with part material over the
//! band's highest point there is not read, as in [`super::rapids_posed`]. The
//! part itself is the solid law's (b2), which sweeps the whole stack of each
//! rapid.
//!
//! A straight rapid along its own axis, away from the tip, is not read: the
//! stack goes back through the place where it stood, and law (c) reads the
//! feed that put it there.
//!
//! The finding is [`Warning::ShankHit`]. What can not be read (a number that is
//! not finite, a lattice of more than [`MAX_POINTS`] points, a rapid too long
//! for the pose count) proves nothing: the rapid is named.
//!
//! Limits. A sliver of stock that is thinner than half a cell can pass between
//! the points of the lattice. A cut of this path is a vertical disc of the
//! cutter's radius about its tip, also where the feed leaned, as law (c) reads
//! it. The flutes are not read: they are the cutter, law (d)'s.

use super::midpose::{self, Pose};
use super::probe::Cutter;
use super::rapid_stack::StandingStock;
use super::rest::Rest;
use super::stock_top_shell::closed_shell;
use super::tilt_band::{self, LineMeet};
use super::traverse_solids::top_over;
use super::types::{Mode, VerifyContext, Warning};
use super::upright::is_upright;

use crate::cl::{normalize_axis, Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

/// The most travel at the stack's far end between two poses, mm:
/// [`midpose`]'s own interval. A wider one is a walk at its count cap.
const STEP: f64 = 0.5;
/// The most lattice points one rapid is read at; past it the rapid is named.
const MAX_POINTS: f64 = 4_000_000.0;
/// The ladder that the overhang planes are rounded up to, mm
/// ([`super::rapids_posed`]'s).
const PLANE: f64 = 0.5;
/// Off-axis travel that a withdrawal along the axis may carry, mm: rounding.
const LIFT_TOL: f64 = 1e-6;

/// A band `(bottom over the tip, radius, length)`.
type Band = (f64, f64, f64);
/// The tip and the unit axis at one place of the rapid.
type At = (Point3, [f64; 3]);

/// The shank and holder bands, each radius grown by the model excess and less
/// the gouge tolerance, as law (d6) reads them. A leaning band stands beside
/// the cutter, so a band no wider than it is read too, as law (c) does.
fn bands(cx: &VerifyContext) -> Vec<Band> {
    if matches!(cx.mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return Vec::new();
    }
    let judged = Cutter::judged(cx.tool, cx.cutter);
    let grow = cx.model_excess.max(0.0) - cx.gouge_tol;
    let real = |&(_, r, len): &Band| !(len <= 0.0 || r <= 0.0);
    judged.shank_bands().into_iter().chain(judged.holder_bands()).filter(real).map(|(above, r, len)| (above, (r + grow).max(0.0), len)).collect()
}

/// Whether this law reads `m`: a rapid with a held or stated pose off the
/// upright, a pose that is no direction included.
fn reads(m: &Move, pose: (Pose, Pose)) -> bool {
    let off = |a: Pose| a.is_some_and(|a| normalize_axis(a).is_none_or(|a| !is_upright(&a)));
    m.kind == MoveKind::Rapid && (off(pose.0) || off(pose.1)) && !withdraws(m, pose)
}

/// Whether `m` is a straight run up its own axis under one pose.
fn withdraws(m: &Move, pose: (Pose, Pose)) -> bool {
    let Some(a) = pose.1.and_then(normalize_axis) else { return false };
    if m.arc.is_some() || midpose::change(pose.0, pose.1).is_some() {
        return false;
    }
    let d = [m.to.x - m.from.x, m.to.y - m.from.y, m.to.z - m.from.z];
    let h = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let off = [d[0] - a[0] * h, d[1] - a[1] * h, d[2] - a[2] * h];
    h >= 0.0 && off[0].hypot(off[1]).hypot(off[2]) <= LIFT_TOL
}

/// The tip and the axis along `m`, both ends included, and the most travel of
/// the stack's far end between two of them. `None` where a place or a pose is
/// no number.
fn places(m: &Move, pose: (Pose, Pose), reach: f64, chord_tol: f64) -> Option<(Vec<At>, f64)> {
    let unit = |a: Pose| a.map_or(Some([0.0, 0.0, 1.0]), normalize_axis);
    let (a, b) = (unit(pose.0)?, unit(pose.1)?);
    if !reach.is_finite() {
        return None;
    }
    let ivs = midpose::intervals(m, a, b, reach, chord_tol);
    let mut out: Vec<At> = Vec::with_capacity(ivs.len() + 1);
    let mut widest = 0.0f64;
    for iv in &ivs {
        let run = (iv.p1.x - iv.p0.x).hypot(iv.p1.y - iv.p0.y).hypot(iv.p1.z - iv.p0.z);
        let turn = (iv.a1[0] - iv.a0[0]).hypot(iv.a1[1] - iv.a0[1]).hypot(iv.a1[2] - iv.a0[2]);
        let step = run + reach * turn;
        if !step.is_finite() {
            return None;
        }
        widest = widest.max(step);
        out.push((iv.p0, iv.a0));
    }
    let last = ivs.last()?;
    out.push((last.p1, last.a1));
    Some((out, widest))
}

/// The plan boxes and the bottoms of the bands along `at`, those alone that
/// come under `top`. `None` when one of them is no number.
fn low_bands(bands: &[Band], at: &[At], excess: f64, top: f64) -> Option<Vec<Placed>> {
    let mut out = Vec::new();
    for &(tip, a) in at {
        for &(above, r, len) in bands {
            let col = tilt_band::lean(&a, above, r, len);
            let low = tip.z + col.lo - col.dip - excess;
            let c = Point2::new(tip.x + col.off.0, tip.y + col.off.1);
            if !(low.is_finite() && c.x.is_finite() && c.y.is_finite() && col.r.is_finite()) {
                return None;
            }
            if low < top {
                out.push(Placed { tip, a, band: (above, r, len), c, r: col.r });
            }
        }
    }
    Some(out)
}

/// One band at one place: the plan circle `c`, `r` holds all of it.
struct Placed {
    tip: Point3,
    a: [f64; 3],
    band: Band,
    c: Point2,
    r: f64,
}

impl Placed {
    /// The lowest point of the band's rim ([`tilt_band`]'s `w = -h`), which is
    /// a corner that falls between the points of a lattice. `None` upright,
    /// where the whole disc is that low.
    fn lowest(&self) -> Option<Point3> {
        let ([ax, ay, az], (above, r, len)) = (self.a, self.band);
        let h = ax.hypot(ay);
        let s = if az >= 0.0 { above } else { above + len };
        // h = (Z - az a) / sin: its plan part is -az (ax, ay) / sin.
        let out = s + r * az / h;
        let p = Point3::new(self.tip.x + ax * out, self.tip.y + ay * out, self.tip.z + s * az - r * h);
        (h > 0.0 && p.is_finite()).then_some(p)
    }
}

/// What the raw geometry says of rapid `m`.
enum Reading {
    /// Each band stays at or over the stock top.
    Clear,
    /// The bands that come under it.
    Low(Vec<Placed>),
    /// It proves nothing.
    Unread,
}

fn read(m: &Move, pose: (Pose, Pose), bands: &[Band], cx: &VerifyContext) -> Reading {
    let reach = bands.iter().map(|&(above, _, len)| above + len).fold(0.0, f64::max);
    let top = cx.stock_top_z - cx.z_tol;
    if !top.is_finite() {
        return Reading::Unread;
    }
    let Some((at, widest)) = places(m, pose, reach, cx.gouge_tol) else { return Reading::Unread };
    // A walk at its count cap: between two of its poses the stack can come
    // lower by that much, so only a rapid that is clear by more is clear.
    let coarse = widest > STEP + 1e-6;
    let top = if coarse { top + widest } else { top };
    match low_bands(bands, &at, cx.model_excess.max(0.0), top) {
        None => Reading::Unread,
        Some(p) if p.is_empty() => Reading::Clear,
        Some(_) if coarse => Reading::Unread,
        Some(p) => Reading::Low(p),
    }
}

/// The leaning rapids of `path` with a shank or holder band under the stock
/// top. Cheap: it reads no grid and no cut, so the caller cuts the program
/// ahead only when a rapid is left.
#[must_use]
pub fn leaning_stack_suspects(path: &Toolpath, cx: &VerifyContext) -> Vec<usize> {
    let bands = bands(cx);
    if bands.is_empty() {
        return Vec::new();
    }
    let poses = midpose::poses(path);
    let rapids = path.moves.iter().zip(poses).enumerate().filter(|(_, (m, pose))| reads(m, *pose));
    rapids.filter(|(_, (m, pose))| !matches!(read(m, *pose, &bands, cx), Reading::Clear)).map(|(i, _)| i).collect()
}

/// Name each of the `suspects` ([`leaning_stack_suspects`]) whose shank or
/// holder meets stock that stands at the rapid. `warns` are the findings so
/// far: a rapid that they name as a rapid in stock or a shank hit is not named
/// again. `bodies` as [`super::verify_bodies`] reads them.
pub fn leaning_stack_hits(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    suspects: &[usize],
    stock: &StandingStock<'_>,
    warns: &mut Vec<Warning>,
) {
    let named: std::collections::HashSet<usize> = warns
        .iter()
        .filter_map(|w| match *w {
            Warning::ShankHit { at, .. } | Warning::RapidInStock { at } => Some(at),
            _ => None,
        })
        .collect();
    let open: Vec<usize> = suspects.iter().copied().filter(|i| !named.contains(i)).collect();
    if open.is_empty() {
        return;
    }
    let (bands, poses) = (bands(cx), midpose::poses(path));
    let rest = Rest::new(path, cx, cx.gouge_tol, bodies);
    // An open shell bounds nothing: the raw stock then stands to its cap.
    let stock = &StandingStock { solid: stock.solid.filter(|s| stock.prior.is_none() && closed_shell(s)), ..*stock };
    for i in open {
        let (Some(m), Some(&pose)) = (path.moves.get(i), poses.get(i)) else { continue };
        let hit = match read(m, pose, &bands, cx) {
            Reading::Clear => false,
            Reading::Unread => true,
            Reading::Low(placed) => meets(&rest, stock, i, &placed),
        };
        if hit {
            warns.push(Warning::ShankHit { at: i, part: false, point: None, short_mm: 0.0 });
        }
    }
}

/// The lattice that a rapid is read on: `nx` by `ny` cells of side `cell`, the
/// first with its corner at `(x0, y0)`. `(ix, iy)` is the place of that cell on
/// the grid of the program ahead.
struct Lattice {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    ix: usize,
    iy: usize,
}

impl Lattice {
    /// The lattice under the `placed` bands; `Ok(None)` is off the grid of the
    /// program ahead, and an error is a lattice that can not be read.
    fn under(placed: &[Placed], stock: &StandingStock<'_>) -> Result<Option<Self>, ()> {
        let span = |f: &dyn Fn(&Placed) -> f64| placed.iter().map(f).fold(f64::INFINITY, f64::min);
        let (x0, x1) = (span(&|p| p.c.x - p.r), -span(&|p| -(p.c.x + p.r)));
        let (y0, y1) = (span(&|p| p.c.y - p.r), -span(&|p| -(p.c.y + p.r)));
        // The grid of the program ahead on its own cells, else an eighth of
        // the narrowest band over the bands' own box.
        let (ox, oy, cell, most) = match stock.prior {
            Some(p) => (p.origin().x, p.origin().y, p.cell(), (p.nx() as f64, p.ny() as f64)),
            None => (x0, y0, (span(&|p| p.band.1) / 8.0).clamp(0.2, 0.5), (f64::INFINITY, f64::INFINITY)),
        };
        if !(cell > 0.0 && [cell, ox, oy, x0, x1, y0, y1].iter().all(|v| v.is_finite())) {
            return Err(());
        }
        let first = |v: f64, o: f64| ((v - o) / cell).floor().max(0.0);
        let last = |v: f64, o: f64, n: f64| ((v - o) / cell).ceil().min(n);
        let (ix, iy) = (first(x0, ox), first(y0, oy));
        let (nx, ny) = (last(x1, ox, most.0) - ix, last(y1, oy, most.1) - iy);
        if nx < 1.0 || ny < 1.0 {
            return Ok(None);
        }
        // A corner and a centre for each cell.
        let points = (nx + 1.0) * (ny + 1.0) * 2.0;
        if points.is_nan() || points > MAX_POINTS {
            return Err(());
        }
        Ok(Some(Self { x0: ox + ix * cell, y0: oy + iy * cell, cell, nx: nx as usize, ny: ny as usize, ix: ix as usize, iy: iy as usize }))
    }
}

/// The points of a lattice, `shift` cells in from its corner: the corners of
/// the cells (0) or their centres (0.5), with the lowest and the highest height
/// at which a band stands on each. No band is `(inf, -inf)`.
struct Points {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    span: Vec<(f64, f64)>,
}

impl Points {
    fn new(l: &Lattice, shift: f64, extra: usize) -> Self {
        let (nx, ny) = (l.nx + extra, l.ny + extra);
        Self { x0: l.x0 + shift * l.cell, y0: l.y0 + shift * l.cell, cell: l.cell, nx, ny, span: vec![(f64::INFINITY, f64::NEG_INFINITY); nx * ny] }
    }

    fn at(&self, ix: usize, iy: usize) -> Point2 {
        Point2::new(self.x0 + ix as f64 * self.cell, self.y0 + iy as f64 * self.cell)
    }

    /// Lay `p` over the points; `tops` also keeps the highest heights.
    fn lay(&mut self, p: &Placed, tops: bool) {
        let (above, r, len) = p.band;
        let range = |c: f64, o: f64, n: usize| {
            let lo = ((c - p.r - o) / self.cell).ceil().max(0.0);
            let hi = ((c + p.r - o) / self.cell).floor().min(n as f64 - 1.0);
            if hi < lo { 0..0 } else { lo as usize..hi as usize + 1 }
        };
        let (xs, ys) = (range(p.c.x, self.x0, self.nx), range(p.c.y, self.y0, self.ny));
        // The band upside down: its lowest point is the band's highest.
        let down = [p.a[0], p.a[1], -p.a[2]];
        let col = tilt_band::lean(&p.a, above, r, len);
        for iy in ys {
            for ix in xs.clone() {
                let q = self.at(ix, iy);
                let (dx, dy) = (q.x - p.tip.x, q.y - p.tip.y);
                let low = match tilt_band::line_meets(&p.a, above, r, len, dx, dy) {
                    LineMeet::Miss => continue,
                    LineMeet::Hit { z_min } => z_min,
                    LineMeet::Enclosure { .. } => col.lo - col.dip,
                };
                let high = match tops.then(|| tilt_band::line_meets(&down, above, r, len, dx, dy)) {
                    Some(LineMeet::Hit { z_min }) => -z_min,
                    _ => col.hi + col.dip,
                };
                if let Some(s) = self.span.get_mut(iy * self.nx + ix) {
                    *s = (s.0.min(p.tip.z + low), s.1.max(p.tip.z + high));
                }
            }
        }
    }
}

/// Whether one of the `placed` bands meets stock that stands before move `at`.
fn meets(rest: &Rest, stock: &StandingStock<'_>, at: usize, placed: &[Placed]) -> bool {
    let cx = rest.cx();
    let l = match Lattice::under(placed, stock) {
        Err(()) => return true,
        Ok(None) => return false, // beside the grid of the program ahead
        Ok(Some(l)) => l,
    };
    let (mut corners, mut centres) = (Points::new(&l, 0.0, 1), Points::new(&l, 0.5, 0));
    for p in placed {
        corners.lay(p, cx.model.is_some());
        centres.lay(p, cx.model.is_some());
    }
    let raw = stock.solid.map(|s| cell_tops(s, &l));
    let excess = cx.model_excess.max(0.0);
    let in_stock = |q: Point2| stock.outline.map_or_else(|| rest.in_stock(q), |o| o.contains(q));
    // Whether `top`, the stock ahead of this path, and its cuts leave stock
    // over the band at a point. A height that is no number is stock.
    let struck = |q: Point2, (low, high): (f64, f64), top: f64| {
        if low == f64::INFINITY {
            return false; // no band stands on this point
        }
        let low = low - excess + cx.z_tol;
        let over = |z: f64| z.partial_cmp(&low).is_none_or(|o| o.is_gt());
        if !over(top.min(cx.stock_top_z)) || (stock.prior.is_none() && !in_stock(q)) || !over(rest.surface_before(q, at)) {
            return false;
        }
        let plane = (high.min(cx.stock_top_z) / PLANE).ceil() * PLANE;
        cx.model.is_none() || rest.part_over(q, plane, at) != Some(true)
    };
    let top_of = |ix: usize, iy: usize| match (stock.prior, &raw) {
        (Some(p), _) => p.top_at(l.ix + ix, l.iy + iy),
        (None, Some(tops)) => tops.get(iy * l.nx + ix).copied().unwrap_or(f64::NAN),
        (None, None) => cx.stock_top_z,
    };
    // The lowest point of each band, exactly.
    let rim = placed.iter().filter_map(|p| p.lowest().map(|low| (p, low))).any(|(p, low)| {
        let (ix, iy) = (((low.x - l.x0) / l.cell).floor(), ((low.y - l.y0) / l.cell).floor());
        if !(ix >= 0.0 && iy >= 0.0 && ix < l.nx as f64 && iy < l.ny as f64) {
            return false; // beside the grid of the program ahead
        }
        let col = tilt_band::lean(&p.a, p.band.0, p.band.1, p.band.2);
        struck(Point2::new(low.x, low.y), (low.z, p.tip.z + col.hi + col.dip), top_of(ix as usize, iy as usize))
    });
    rim || (0..l.ny).any(|iy| {
        (0..l.nx).any(|ix| {
            let top = top_of(ix, iy);
            if top == f64::NEG_INFINITY {
                return false; // no stock in this cell
            }
            let of = |p: &Points, ix: usize, iy: usize| {
                let span = p.span.get(iy * p.nx + ix).copied().unwrap_or((f64::NAN, f64::NAN));
                struck(p.at(ix, iy), span, top)
            };
            of(&centres, ix, iy) || [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|&(dx, dy)| of(&corners, ix + dx, iy + dy))
        })
    })
}

/// The highest that the closed shell `solid` stands over each cell of `l`;
/// `-inf` where it does not stand.
fn cell_tops(solid: &[Triangle], l: &Lattice) -> Vec<f64> {
    let mut tops = vec![f64::NEG_INFINITY; l.nx * l.ny];
    let half = l.cell * 0.5;
    for t in solid {
        let range = |v: [f64; 3], o: f64, n: usize| {
            let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let first = ((lo - o) / l.cell).floor() - 1.0;
            let last = ((hi - o) / l.cell).ceil() + 1.0;
            first.clamp(0.0, n as f64) as usize..last.clamp(0.0, n as f64) as usize
        };
        for iy in range([t.a.y, t.b.y, t.c.y], l.y0, l.ny) {
            for ix in range([t.a.x, t.b.x, t.c.x], l.x0, l.nx) {
                let c = Point2::new(l.x0 + (ix as f64 + 0.5) * l.cell, l.y0 + (iy as f64 + 0.5) * l.cell);
                if let (Some(z), Some(top)) = (top_over(std::iter::once(t), c, c, half), tops.get_mut(iy * l.nx + ix)) {
                    *top = top.max(z);
                }
            }
        }
    }
    tops
}

#[cfg(test)]
#[path = "rapid_stack_lean_tests.rs"]
mod tests;
