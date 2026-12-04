//! The entry in its level (#4300): a lead in the plane crosses no cut, no
//! stay-down link and no lead of the level; nor do the exit lead-out and
//! the stretches of a descent at the depth of the level (#4629). The swath of the cuts and
//! links already made at the depth of the level is a cleared column. Each
//! move of the level is a feed at one depth, so a proper crossing of two
//! of them is the verifier's crossing law. The tool disc that walks a cut
//! at the depth of the level takes all the stock above that depth under
//! it, so a descent whose whole disc stays in that swath meets no stock.
//! Provenance: the proper crossing of two segments as in O'Rourke,
//! "Computational Geometry in C" (2nd ed., 1998), ch. 1, through
//! `camcraft_geometry::geo2d::segments_cross`; the swept disc of the cutter
//! as in Held (1991). No vendor material consulted.

use super::exit::Exit;
use super::proof::Entry;
use super::room::{geo, path_of};
use crate::link::Level;
use crate::region::KernelRegion;
use crate::verdict::{Refusal, Stage, Verdict};
use crate::{KERNEL_TOL, Point2, Region};
use camcraft_geometry::geo2d::segments_cross;

/// Refusal reason: a lead that crosses another move of its level.
pub const LEAD_CROSSES: &str = "a lead must not cross a cut, a link or a lead of its level";
/// Refusal reason: a descent whose stretch at the depth of the level crosses
/// a move of its level (#4629).
pub const DESCENT_CROSSES: &str = "a descent at the depth of its level must not cross a cut, a link or a lead of it";
/// Fallback reason: each lead-out arc that fits crosses a move of the level
/// (#4629), so the tool goes straight up.
pub const LEAD_OUT_CROSSES: &str = "each lead-out arc that fits crosses a cut, a link or a lead of its level";

/// A path of the level at its depth, with its bounds.
#[derive(Clone, Debug)]
pub struct Move {
    pts: Vec<Point2>,
    lo: Point2,
    hi: Point2,
}

impl Move {
    fn of(pts: Vec<Point2>) -> Self {
        let lo = pts.iter().fold(Point2::new(f64::INFINITY, f64::INFINITY), |m, p| Point2::new(m.x.min(p.x), m.y.min(p.y)));
        let hi = pts.iter().fold(Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY), |m, p| Point2::new(m.x.max(p.x), m.y.max(p.y)));
        Self { pts, lo, hi }
    }
    /// True when the segment `a`-`b` crosses this path properly. A touch or
    /// a shared end is no crossing: a lead ends on the start of its cut.
    fn crossed_by(&self, a: Point2, b: Point2) -> bool {
        let off = a.x.min(b.x) > self.hi.x || a.x.max(b.x) < self.lo.x || a.y.min(b.y) > self.hi.y || a.y.max(b.y) < self.lo.y;
        !off && self.pts.windows(2).any(|w| segments_cross(a, b, w[0], w[1]))
    }
}

/// The moves of `level` at its depth: the cuts made, the cuts planned and
/// the stay-down paths and leads before the entry.
pub(super) fn moves(level: Level<'_>) -> Vec<Move> {
    let cuts = level.made().iter().chain(level.planned()).map(path_of);
    cuts.chain(level.links().iter().cloned()).filter(|p| p.len() >= 2).map(Move::of).collect()
}

/// True when a segment of `path` crosses one of `moves`.
pub(super) fn crosses(moves: &[Move], path: &[Point2]) -> bool {
    path.windows(2).any(|w| moves.iter().any(|m| m.crossed_by(w[0], w[1])))
}

/// The cleared area of the level at `depth` (where the descent ends):
/// `cleared`, with the swath of the tool disc along each run of a cut made
/// at `depth` or deeper (#4556: a helix clears one pitch less each turn
/// up), and along each stay-down path and lead of `level`. A path or a
/// lead carries no depth: it feeds where a made cut ends, so it counts
/// only when each cut made is at `depth` or deeper.
pub(super) fn cleared_of(cleared: &Region, r: &KernelRegion, level: Level<'_>, depth: f64) -> Result<Region, Refusal> {
    let Some(p) = r.planar() else {
        return Ok(cleared.clone());
    };
    let flat = level.made().iter().all(|c| c.all_at(depth));
    let links = level.links().iter().filter(|_| flat).cloned();
    let paths: Vec<Vec<Point2>> = level.made().iter().flat_map(|c| c.runs_at(depth)).chain(links).filter(|q| !q.is_empty()).collect();
    if paths.is_empty() {
        return Ok(cleared.clone());
    }
    let swath = geo(Region::sweep(&paths, p.tool().radius()))?;
    if cleared.is_empty() { Ok(swath) } else { geo(cleared.union(&swath)) }
}

/// The lead of `e` in the plane, if it has one: the caller adds it to the
/// paths of the level, so that a later link or lead does not cross it.
#[must_use]
pub fn lead_path(e: &Entry) -> Option<Vec<Point2>> {
    e.lead().map(|l| l.pts().iter().map(|q| q.at()).collect())
}

/// The stretches of the descent of `e` that feed at the depth of the level
/// (the depth where the descent ends), in the plane. The crossing law holds
/// feeds at one depth (#4629): a helix or a ramp that is above the level
/// meets no move of it there, but a stretch at its depth is a feed of the
/// level as each cut is.
#[must_use]
pub fn descent_at_depth(e: &Entry) -> Vec<Vec<Point2>> {
    let Some(d) = e.descent().last().map(|q| q.depth()) else { return Vec::new() };
    let mut out: Vec<Vec<Point2>> = Vec::new();
    let mut run: Vec<Point2> = Vec::new();
    for q in e.approach().last().into_iter().chain(e.descent()) {
        if (q.depth() - d).abs() <= KERNEL_TOL {
            run.push(q.at());
        } else if run.len() >= 2 {
            out.push(std::mem::take(&mut run));
        } else {
            run.clear();
        }
    }
    if run.len() >= 2 {
        out.push(run);
    }
    out
}

/// `v` when the lead of its entry and each stretch of its descent at the
/// depth of the level cross no move of `level`, else the refusal
/// [`LEAD_CROSSES`] or [`DESCENT_CROSSES`] at the start of the crossing
/// path. A planner that does not read the level is held to the law this
/// way.
pub(super) fn checked(v: Verdict<Entry>, level: Level<'_>) -> Result<Verdict<Entry>, Refusal> {
    let Some(e) = v.out() else { return Ok(v) };
    let all = moves(level);
    let paths = lead_path(e).map(|l| (l, LEAD_CROSSES)).into_iter().chain(descent_at_depth(e).into_iter().map(|q| (q, DESCENT_CROSSES)));
    for (path, why) in paths {
        if crosses(&all, &path) {
            let at = path.first().copied().unwrap_or(Point2::new(0.0, 0.0));
            return Err(Refusal::new(Stage::Entry, why).at(at));
        }
    }
    Ok(v)
}

/// `x` when its lead-out crosses no move of `level`, else the exit with no
/// lead-out that names [`LEAD_OUT_CROSSES`]: the tool goes straight up from
/// the end of the cut. A planner that does not read the level is held to
/// the law this way (#4629).
pub(super) fn checked_exit(x: Exit, level: Level<'_>) -> Result<Exit, Refusal> {
    let out: Option<Vec<Point2>> = x.lead_out().map(|l| l.iter().map(|q| q.at()).collect());
    match out {
        Some(path) if crosses(&moves(level), &path) => x.lifted(LEAD_OUT_CROSSES),
        _ => Ok(x),
    }
}
