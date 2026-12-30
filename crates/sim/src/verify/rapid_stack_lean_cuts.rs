//! #9769: leaning-cut stock removal for law (d7) (`rapid_stack_lean`).
//!
//! Law (d7) builds `Rest` across the whole path, and `Rest` treats every cut as
//! an infinite upright column above its tip. When an earlier cut leaned, that
//! column cleared standing stock above the leaning cutter. This module keeps
//! upright cuts in `Rest` and models leaning cuts by the tilted volume their
//! flutes actually swept (cylinder plus ball tip when applicable), never
//! over-clearing standing metal above the tool.
//!
//! **Never more than the real cut.** What a cut clears here hides metal, so each
//! doubt makes it smaller. A piece of an arc or of a turn is one straight sweep
//! at one pose, less the farthest that the real tool can stand off it: the
//! sagitta of the chord, and the proven swing of the pose. Where the way between
//! the two ends is not known (a turn that a machine can make either way round,
//! an arc at the limit of its chords) the cut clears the tool at its two ends
//! alone. A cutter that is not known clears nothing.
//!
//! Provenance: our own swept-cylinder / swept-sphere coverage math for `Rest`
//! separation; no vendor material consulted.

use super::midpose::{self, Pose};
use super::probe::Cutter;
use super::rapid_stack_lean_sweep::{Reading, swept_ball_span, swept_cyl_span};
use super::rapid_stack_lean_turn::{two_ways, unit};
use super::types::{Mode, VerifyContext};
use super::upright::is_upright;

use crate::cl::{MAX_ARC_CHORDS, Move, MoveKind, Toolpath, normalize_axis};
use crate::geo2d::Point2;
use crate::geometry::Point3;

const MAX_GRID_CELLS: usize = 250_000;
/// The least height that the cuts must clear at a band, mm.
const GRAZE: f64 = 1e-9;
/// What the outline of a piece is grown by in the index, mm: rounding.
const ROUND: f64 = 1e-6;

fn pose_is_upright(p: Pose) -> bool {
    p.is_none_or(|v| normalize_axis(v).is_some_and(|a| is_upright(&a)))
}

/// Returns a copy of `path` whose leaning cutting moves are marked `Rapid`
/// so `Rest` keeps only upright cuts (preserving move indices and `bodies`).
/// Returns `None` when no leaning cuts exist or in `Mode::Undercut`.
pub(super) fn upright_only_path(path: &Toolpath, poses: &[(Pose, Pose)], mode: Mode) -> Option<Toolpath> {
    if mode == Mode::Undercut {
        return None;
    }
    let has_leaning = path
        .moves
        .iter()
        .zip(poses)
        .any(|(m, &(p0, p1))| m.kind != MoveKind::Rapid && (!pose_is_upright(p0) || !pose_is_upright(p1)));
    if !has_leaning {
        return None;
    }
    let mut copy = path.clone();
    for (m, &(p0, p1)) in copy.moves.iter_mut().zip(poses) {
        if m.kind != MoveKind::Rapid && (!pose_is_upright(p0) || !pose_is_upright(p1)) {
            m.kind = MoveKind::Rapid;
        }
    }
    Some(copy)
}

#[derive(Clone, Copy)]
struct CutShape {
    r: f64,
    s0: f64,
    s1: f64,
    /// The place of the ball's centre up the axis, and its radius.
    ball: Option<(f64, f64)>,
}

impl CutShape {
    /// `None` for a tool whose cutting shape is not known. The square cylinder that
    /// [`Cutter::judged`] puts in the place of a cutter it can not read is larger
    /// than the real one: safe where steel must not hit, wrong where it clears. A
    /// drawn outline is an outer bound too.
    fn from_context(cx: &VerifyContext<'_>) -> Option<Self> {
        if cx.mode == Mode::Undercut {
            return None;
        }
        let real = cx.cutter?;
        let c = Cutter::judged(cx.tool, Some(real));
        let cutting = |c: Cutter| Cutter { body: None, neck: None, ..c };
        if cutting(c) != cutting(real) || c.outline.is_some() || c.undercut.is_some() || !c.radius.is_finite() || c.radius <= 0.0 || !c.flute_len.is_finite() || c.flute_len <= 0.0 {
            return None;
        }
        let r = c.radius;
        let is_ball = c.pilot.is_none()
            && c.tip_angle == 0.0
            && (c.corner_r - r).abs() <= 1e-6
            && c.flute_len >= 2.0 * r;
        let tip_h = if is_ball { r } else { c.tip_height() };
        if !tip_h.is_finite() || tip_h < 0.0 {
            return None;
        }
        let s1 = c.flute_len;
        if s1 <= tip_h && !is_ball {
            return None;
        }
        Some(Self { r, s0: tip_h, s1, ball: is_ball.then_some((r, r)) })
    }

    /// This cutter without all that is `round` mm or less from its skin. Under the
    /// flutes of a ball there is no skin, so their low end stays.
    fn less(self, round: f64) -> Self {
        let s0 = if self.ball.is_some() { self.s0 } else { self.s0 + round };
        Self { r: self.r - round, s0, s1: self.s1 - round, ball: self.ball.map(|(up, r)| (up, r - round)) }
    }
}

struct Piece {
    at: usize,
    p0: Point3,
    p1: Point3,
    a: [f64; 3],
    r: f64,
    s0: f64,
    s1: f64,
    ball: Option<(f64, f64)>,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    min_z: f64,
    max_z: f64,
}

impl Piece {
    fn new(at: usize, p0: Point3, p1: Point3, a: [f64; 3], shape: CutShape, shrink_r: f64, shrink_s: f64) -> Option<Self> {
        let (r, s0, s1) = (shape.r - shrink_r, shape.s0 + shrink_s, shape.s1 - shrink_s);
        let ball = shape.ball.map(|(up, r)| (up, r - shrink_r)).filter(|b| b.1 > 0.0);
        let cyl_ok = r > 0.0 && s1 > s0;
        if !cyl_ok && ball.is_none() {
            return None;
        }
        let (r, s0, s1) = if cyl_ok { (r, s0, s1) } else { (0.0, 0.0, 0.0) };
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_z, mut max_z) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut expand = |p: Point3, s: f64, rad: f64| {
            let (cx, cy, cz) = (p.x + s * a[0], p.y + s * a[1], p.z + s * a[2]);
            min_x = min_x.min(cx - rad);
            max_x = max_x.max(cx + rad);
            min_y = min_y.min(cy - rad);
            max_y = max_y.max(cy + rad);
            min_z = min_z.min(cz - rad);
            max_z = max_z.max(cz + rad);
        };
        for p in [p0, p1] {
            if cyl_ok {
                expand(p, s0, r);
                expand(p, s1, r);
            }
            if let Some((off, br)) = ball {
                expand(p, off, br);
            }
        }
        [min_x, max_x, min_y, max_y, min_z, max_z]
            .iter()
            .all(|v| v.is_finite())
            .then_some(Self { at, p0, p1, a, r, s0, s1, ball, min_x, max_x, min_y, max_y, min_z, max_z })
    }

    /// Whether the box round this piece holds a part of the vertical line `q` in one
    /// of the heights `open`.
    fn near(&self, q: Point2, open: &[(f64, f64)]) -> bool {
        q.x >= self.min_x && q.x <= self.max_x && q.y >= self.min_y && q.y <= self.max_y && open.iter().any(|&(lo, hi)| self.min_z < hi && self.max_z > lo)
    }

    /// The X range that this piece can touch at a Y from `y0` to `y1`, never too small.
    /// Its plan outline is the convex hull of its axis points, grown by its radius. So a
    /// point of it is no more than the radius from a point of the hull, and the ends of
    /// that part of the hull are on the lines between two of the axis points.
    fn x_range(&self, y0: f64, y1: f64) -> Option<(f64, f64)> {
        let cyl = self.r > 0.0 && self.s1 > self.s0;
        let grow = self.ball.map_or(0.0, |b| b.1).max(if cyl { self.r } else { 0.0 }) + ROUND;
        let (lo, hi) = (y0 - grow, y1 + grow);
        let up = [cyl.then_some(self.s0), cyl.then_some(self.s1), self.ball.map(|b| b.0)];
        let plan = |p: Point3| up.map(|s| s.map(|s| (p.x + s * self.a[0], p.y + s * self.a[1])));
        let ends = [plan(self.p0), plan(self.p1)];
        let points = || ends.iter().flatten().copied().flatten();
        let mut out: Option<(f64, f64)> = None;
        for (i, a) in points().enumerate() {
            for b in points().skip(i) {
                let (a, b) = if a.1 <= b.1 { (a, b) } else { (b, a) };
                if b.1 < lo || a.1 > hi {
                    continue;
                }
                let x = |y: f64| if b.1 > a.1 { a.0 + (b.0 - a.0) * ((y - a.1) / (b.1 - a.1)).clamp(0.0, 1.0) } else { a.0 };
                for x in [if a.1 < lo { x(lo) } else { a.0 }, if b.1 > hi { x(hi) } else { b.0 }] {
                    out = Some(out.map_or((x, x), |(l, h)| (l.min(x), h.max(x))));
                }
            }
        }
        out.map(|(l, h)| (l - grow, h + grow))
    }

    /// The heights on the vertical line `q` that this piece clears: its flutes, its ball.
    fn spans(&self, q: Point2, how: Reading) -> [Option<(f64, f64)>; 2] {
        let flutes = (self.r > 0.0 && self.s1 > self.s0).then(|| swept_cyl_span(self.p0, self.p1, self.a, self.s0, self.s1, self.r, q, how)).flatten();
        [flutes, self.ball.and_then(|(off, br)| swept_ball_span(self.p0, self.p1, self.a, off, br, q, how))]
    }
}

/// The pieces that the leaning cut `m`, move `at`, clears together with the `round` mm
/// about them.
fn pieces_of(at: usize, m: &Move, (p0, p1): (Pose, Pose), whole: CutShape, round: f64, gouge_tol: f64, out: &mut Vec<Piece>) {
    let shape = whole.less(round);
    let (Some(a0), Some(a1)) = (unit(p0), unit(p1)) else { return };
    let held = midpose::change(p0, p1).is_none();
    if m.arc.is_none() && held {
        out.extend(Piece::new(at, m.from, m.to, a0, shape, 0.0, 0.0));
        return;
    }
    // The tool stands at the two ends, whatever the way between them.
    out.extend(Piece::new(at, m.from, m.from, a0, shape, 0.0, 0.0));
    out.extend(Piece::new(at, m.to, m.to, a1, shape, 0.0, 0.0));
    // The tolerance that `midpose` cuts the chords by.
    let tol = if gouge_tol.is_finite() && gouge_tol > 0.0 { gouge_tol } else { 0.01 };
    if two_ways(a0, a1) || (m.arc.is_some() && m.segments3(tol).len() >= MAX_ARC_CHORDS) {
        return;
    }
    // How far a place of a chord is from the arc. At a held pose the nearest place of
    // the arc counts: the sagitta. In a turn the place of the same pose counts, and that
    // one also slips along the arc: less than 1.24 sagittas on a chord of up to a half
    // circle, and no more than the diameter, 2 `tol`, on a longer one.
    let off = match (m.arc, held) {
        (None, _) => 0.0,
        (Some(_), true) => tol,
        (Some(_), false) => 2.0 * tol,
    };
    let ivs = midpose::even_intervals(m, a0, a1, whole.s1, tol);
    let last = ivs.len().saturating_sub(1);
    for (k, iv) in ivs.iter().enumerate() {
        if !held && k < last {
            out.extend(Piece::new(at, iv.p1, iv.p1, iv.a1, shape, off, off));
        }
        // `swing` bounds each pose of the interval, not its ends alone. A place `s` up
        // the axis goes sideways by `s` swing or less, and along the axis by a radius
        // times swing and a term of the second order. No number gives no piece.
        let shrink_r = off + whole.s1 * iv.swing;
        let shrink_s = off + (whole.r + whole.s0 * iv.swing) * iv.swing;
        out.extend(Piece::new(at, iv.p0, iv.p1, iv.am, shape, shrink_r, shrink_s));
    }
}

/// Spatial index of leaning cutting pieces in the path.
pub(super) struct LeaningCuts {
    pieces: Vec<Piece>,
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<usize>>,
}

impl LeaningCuts {
    pub(super) fn empty() -> Self {
        Self { pieces: Vec::new(), x0: 0.0, y0: 0.0, cell: 1.0, nx: 0, ny: 0, cells: Vec::new() }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// The first move whose cut clears metal.
    pub(super) fn first(&self) -> Option<usize> {
        self.pieces.first().map(|p| p.at)
    }

    /// The leaning cuts of `path`. Each clears a place only together with the `round` mm
    /// about it: 0 is the cut itself.
    pub(super) fn new(path: &Toolpath, poses: &[(Pose, Pose)], cx: &VerifyContext<'_>, round: f64) -> Self {
        let Some(shape) = CutShape::from_context(cx) else {
            return Self::empty();
        };
        let mut pieces = Vec::new();
        for (at, (m, &(p0, p1))) in path.moves.iter().zip(poses).enumerate() {
            if m.kind != MoveKind::Rapid && !(pose_is_upright(p0) && pose_is_upright(p1)) && m.is_finite() {
                pieces_of(at, m, (p0, p1), shape, round, cx.gouge_tol, &mut pieces);
            }
        }
        if pieces.is_empty() {
            return Self::empty();
        }
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for p in &pieces {
            min_x = min_x.min(p.min_x);
            max_x = max_x.max(p.max_x);
            min_y = min_y.min(p.min_y);
            max_y = max_y.max(p.max_y);
        }
        let (span_x, span_y) = ((max_x - min_x).max(1.0), (max_y - min_y).max(1.0));
        let mut cell = (shape.r * 2.0).max(2.0);
        while ((span_x / cell).ceil() as usize).saturating_mul((span_y / cell).ceil() as usize) > MAX_GRID_CELLS {
            cell *= 2.0;
        }
        let (nx, ny) = (((span_x / cell).ceil() as usize).max(1), ((span_y / cell).ceil() as usize).max(1));
        let mut cells = vec![Vec::new(); nx * ny];
        for (idx, p) in pieces.iter().enumerate() {
            // The cells that its outline can touch, row by row: the box of a long diagonal
            // cut holds many more.
            let place = |v: f64, from: f64, n: usize| (((v - from) / cell).floor().max(0.0) as usize).min(n - 1);
            for iy in place(p.min_y, min_y, ny)..=place(p.max_y, min_y, ny) {
                let y = min_y + iy as f64 * cell;
                let Some((lo, hi)) = p.x_range(y, y + cell) else { continue };
                for ix in place(lo.max(p.min_x), min_x, nx)..=place(hi.min(p.max_x), min_x, nx) {
                    cells[iy * nx + ix].push(idx);
                }
            }
        }
        Self { pieces, x0: min_x, y0: min_y, cell, nx, ny, cells }
    }

    /// Returns `true` when earlier leaning cuts sweep clean every placed band
    /// segment below `standing_top` at `q`. Without a span the `fallback` is read.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn covers_bands(
        &self,
        q: Point2,
        at: usize,
        spans: impl Iterator<Item = (f64, f64)>,
        fallback: Option<(f64, f64)>,
        excess: f64,
        z_tol: f64,
        standing_top: f64,
    ) -> bool {
        let mut spans = spans.peekable();
        let fallback = fallback.filter(|_| spans.peek().is_none());
        let mut open = Vec::new();
        for (lo, hi) in spans.chain(fallback) {
            let (lo, hi) = (lo - excess + z_tol, (hi + excess).min(standing_top));
            if !(lo.is_finite() && hi.is_finite()) {
                return false;
            }
            if lo < standing_top {
                // A graze has no height: the cuts must go past it.
                open.push((lo, hi.max(lo + GRAZE)));
            }
        }
        let mut open = merged(open);
        if open.is_empty() {
            return true;
        }
        // The newest cuts first: a rapid mostly goes where its tool just cut. The inner
        // spans are cheap and never too large, so a point in open air ends in that round.
        for how in [Reading::Inner, Reading::Exact] {
            for piece in self.at(q).iter().rev().filter_map(|&i| self.pieces.get(i)) {
                if piece.at >= at || !piece.near(q, &open) {
                    continue;
                }
                for span in piece.spans(q, how).into_iter().flatten() {
                    open = less(&open, span);
                }
                if open.is_empty() {
                    return true;
                }
            }
        }
        false
    }

    /// The pieces in the grid cell of `q`.
    fn at(&self, q: Point2) -> &[usize] {
        let (fx, fy) = ((q.x - self.x0) / self.cell, (q.y - self.y0) / self.cell);
        if !(fx >= 0.0 && fy >= 0.0 && fx < self.nx as f64 && fy < self.ny as f64) {
            return &[];
        }
        self.cells.get((fy as usize) * self.nx + (fx as usize)).map_or(&[], Vec::as_slice)
    }
}

/// `spans` in order, those that touch as one.
fn merged(mut spans: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in spans {
        match out.last_mut() {
            Some(l) if lo <= l.1 => l.1 = l.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// What is left of the heights `open` without `(lo, hi)`.
fn less(open: &[(f64, f64)], (lo, hi): (f64, f64)) -> Vec<(f64, f64)> {
    open.iter().flat_map(|&(a, b)| [(a, b.min(lo)), (a.max(hi), b)]).filter(|(a, b)| a < b).collect()
}

#[cfg(test)]
#[path = "rapid_stack_lean_cuts_tests.rs"]
mod tests;
