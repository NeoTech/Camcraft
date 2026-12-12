//! The boundary pass of the Parallel 3D Finish (#5591): one pass around
//! the raster's own frame before the raster lines, so that the heavy
//! cut at the edge of the region is taken once, at its own feed, and
//! the lines after it engage only their stepover.
//!
//! - **Where.** The raster spans the shallow facets' padded bounds in
//!   its own `(u, v)` frame: lines along `u` from `umin` to `umax`,
//!   stepped along `v` from `vmin` to `vmax`. The boundary pass walks the
//!   four sides of that rectangle. Each side is marched by the raster's
//!   own laws (`march::march_curve` with the raster's ground, chord and
//!   step budgets), so each sample is a centre that the raster itself
//!   could have cut, and air stretches are dropped as the lines drop
//!   them. A side is marched on its own, so a corner is a sample and
//!   never a chord across it.
//! - **Order.** The pass starts at the frame corner nearest the first
//!   sample of the raster and comes back to it. `climb` runs it
//!   clockwise (material inside the frame on the tool's right with a
//!   clockwise spindle), else counterclockwise.
//! - **Feed.** The pass's cutting moves carry the boundary feed. Its
//!   own breaks and the link into the raster follow the raster's link
//!   laws (`march::emit_runs`).
//! - **Link.** The pass ends near the raster's first sample. The link is
//!   one feed move at the two points' own heights where the exact sweep
//!   clears it (`gaplink::straight_ok`), else the raster's clearance hop.
//!
//! Without a boundary pass nothing here runs, and the raster is the
//! path of every earlier file, byte for byte.
//!
//! Provenance: first principles - a closed pass along the outline of a
//! raster region before its zigzag is the common finishing practice of
//! machining handbooks; the march, link and sweep laws are this crate's
//! own. No vendor material consulted.

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::finish_seam::parallel_direction;
use super::gaplink::straight_ok;
use super::grid::SupSet;
use super::march::{emit_runs, march_curve, push_run_pt};
use super::params::{validate, Finish3DParams, FinishPattern};
use super::raster::{parallel_angle_refusal, raster_pass_seamed, rings_and_tail};
use super::raster_seam::RasterSeam;
use super::support::build_sups;

/// The Parallel 3D Finish ([`super::parallel_with_angle`]) with the
/// boundary pass first, its cutting moves at `boundary_feed` (mm/min).
/// Refused by name on any other pattern and for a feed that is not a
/// positive number. The waterline rings and the clearance exit follow
/// the raster as on the plain path.
pub fn parallel_with_boundary(
    facets: &[Triangle],
    p: &Finish3DParams,
    direction_angle: f64,
    boundary_feed: f64,
) -> Result<Toolpath, GenError> {
    if !matches!(p.pattern, FinishPattern::Parallel) {
        return Err(GenError::Invalid(format!(
            "the 3D Finish boundary pass runs on the one-direction Parallel raster only, not on {:?} - pick \
             the Parallel pattern, or turn the boundary pass off",
            p.pattern
        )));
    }
    if !(boundary_feed.is_finite() && boundary_feed > 0.0) {
        return Err(GenError::Invalid(format!(
            "the 3D Finish boundary feed must be a positive number of mm/min, not {boundary_feed}"
        )));
    }
    if let Some(why) = parallel_angle_refusal(direction_angle) {
        return Err(GenError::Invalid(why.into()));
    }
    validate(p, facets)?;
    let r = p.tool_diameter * 0.5;
    let sups = build_sups(facets, r);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    let dir = parallel_direction(direction_angle);
    let seam = RasterSeam::default();
    let ends = raster_pass_seamed(&mut b, p, r, &sups, dir, false, p.tolerance, &seam, Some(boundary_feed))?;
    rings_and_tail(b, p, r, facets, ends.is_some())
}

/// The rectangle that a raster in the direction `(ux, uy)` spans: `u`
/// along the lines, `v` across them, and the flattest shallow normal's
/// `z` (the scallop law's spacing factor).
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) u: (f64, f64),
    pub(super) v: (f64, f64),
    pub(super) mz_min: f64,
    dir: (f64, f64),
}

impl Frame {
    /// The frame of the shallow supports, or `None` when no support is
    /// shallow (an all-steep model: the rings alone carry it).
    pub(super) fn of(sups: &SupSet, (ux, uy): (f64, f64)) -> Option<Self> {
        let (mut umin, mut umax, mut vmin, mut vmax) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        let mut mz_min = 1.0f64;
        let (vx, vy) = (-uy, ux);
        for s in sups.iter().filter(|s| s.shallow) {
            for (px, py) in [(s.xmin, s.ymin), (s.xmax, s.ymin), (s.xmax, s.ymax), (s.xmin, s.ymax)] {
                umin = umin.min(px * ux + py * uy);
                umax = umax.max(px * ux + py * uy);
                vmin = vmin.min(px * vx + py * vy);
                vmax = vmax.max(px * vx + py * vy);
            }
            mz_min = mz_min.min(s.m.z);
        }
        (umin <= umax).then_some(Self { u: (umin, umax), v: (vmin, vmax), mz_min, dir: (ux, uy) })
    }

    /// The XY point at `u = t`, `v = v`.
    pub(super) fn at(&self, t: f64, v: f64) -> Point2 {
        let (ux, uy) = self.dir;
        Point2::new(ux * t - uy * v, uy * t + ux * v)
    }

    /// The `(u, v)` rectangle that the samples of `runs` span, as four
    /// corners counterclockwise from `(umin, vmin)`; `None` without a
    /// sample. The padded frame's own edge stands a ball radius off the
    /// ground, where a march finds nothing to stand on - the cut lines
    /// say where the ground is.
    fn corners_of(&self, runs: &[Vec<(Point2, f64)>]) -> Option<[Point2; 4]> {
        let (ux, uy) = self.dir;
        let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for (q, _) in runs.iter().flatten() {
            let (u, v) = (q.x * ux + q.y * uy, q.y * ux - q.x * uy);
            (u0, u1, v0, v1) = (u0.min(u), u1.max(u), v0.min(v), v1.max(v));
        }
        (u0 <= u1 && v0 <= v1).then(|| [self.at(u0, v0), self.at(u1, v0), self.at(u1, v1), self.at(u0, v1)])
    }
}

/// The march budgets of the raster, handed over as they are.
#[derive(Clone, Copy, Debug)]
pub(super) struct Budget {
    pub(super) delta0: f64,
    pub(super) eps_chord: f64,
    pub(super) floor_mm: f64,
}

/// The boundary pass's runs: the four sides of the rectangle that the
/// raster's `runs` span in `frame`, marched from the corner nearest the
/// raster's first sample, in the direction that `climb` asks, with the
/// pieces that meet at a corner joined into one run.
pub(super) fn frame_runs(
    frame: &Frame,
    p: &Finish3DParams,
    sup: &impl Fn(Point2) -> Option<f64>,
    budget: Budget,
    lines: &[Vec<(Point2, f64)>],
) -> Vec<Vec<(Point2, f64)>> {
    let Some(mut cs) = frame.corners_of(lines) else { return Vec::new() };
    let first = lines.first().and_then(|run| run.first()).map(|s| s.0);
    if p.climb {
        cs.reverse();
    }
    let start = first.map_or(0, |q| {
        (0..4)
            .min_by(|&a, &b| {
                let (da, db) = ((cs[a].x - q.x).hypot(cs[a].y - q.y), (cs[b].x - q.x).hypot(cs[b].y - q.y));
                da.total_cmp(&db)
            })
            .unwrap_or(0)
    });
    let mut runs: Vec<Vec<(Point2, f64)>> = Vec::new();
    for k in 0..4 {
        let (a, c) = (cs[(start + k) % 4], cs[(start + k + 1) % 4]);
        let len = (c.x - a.x).hypot(c.y - a.y);
        if len.is_nan() || len <= 0.0 {
            continue;
        }
        let pos = |t: f64| Point2::new(a.x + (c.x - a.x) * t / len, a.y + (c.y - a.y) * t / len);
        let pieces = march_curve(
            0.0,
            len,
            &pos,
            &|s, e| (e - s).abs(),
            &|_| 1.0,
            sup,
            budget.delta0,
            p.tolerance,
            budget.eps_chord,
            budget.floor_mm,
        );
        for piece in pieces {
            join(&mut runs, piece);
        }
    }
    runs
}

/// Append `piece` to the last run when it starts where that run ends (a
/// corner both sides reached), else as a run of its own.
fn join(runs: &mut Vec<Vec<(Point2, f64)>>, piece: Vec<(Point2, f64)>) {
    let Some(&(q0, _)) = piece.first() else { return };
    match runs.last_mut() {
        Some(last) if last.last().is_some_and(|(q, _)| q.x == q0.x && q.y == q0.y) => {
            for (q, c) in piece {
                push_run_pt(last, q, c);
            }
        }
        _ => runs.push(piece),
    }
}

/// Emit the boundary pass at `feed`, then the raster `runs` at the
/// operation's feed, linked by one straight feed where the sweep clears
/// it, else by the raster's own hop.
#[allow(clippy::too_many_arguments)] // the raster's emit inputs plus the pass
pub(super) fn emit(
    b: &mut PathBuilder,
    p: &Finish3DParams,
    r: f64,
    sups: &SupSet,
    pass: &[Vec<(Point2, f64)>],
    runs: &[Vec<(Point2, f64)>],
    feed: f64,
    continuing: bool,
) {
    if pass.is_empty() {
        b.note("3D Finish boundary pass: no ground on the raster's frame stands a cut - the lines run without it".to_owned());
        emit_runs(b, p, r, sups, runs, continuing);
        return;
    }
    let q = Finish3DParams { feed, ..*p };
    emit_runs(b, &q, r, sups, pass, continuing);
    let Some(&(s0, c0)) = runs.first().and_then(|run| run.first()) else { return };
    let (cur, next) = (b.at(), Point3::new(s0.x, s0.y, c0 - r));
    let linked = straight_ok(cur, next, r, sups);
    if linked {
        b.push(crate::cl::MoveKind::Feed, next, Some(p.feed));
    }
    b.note(format!(
        "3D Finish boundary pass: one pass around the raster's frame at {feed:.1} mm/min before the lines{}",
        if linked { ", linked to the first line without a retract" } else { "; the link to the first line retracts (no clear straight route)" }
    ));
    emit_runs(b, p, r, sups, runs, !linked);
}
