//! Uncompensated pass-move wall clearance checks for wear cutter compensation
//! on straight-then-arc leads (#9911).
//!
//! Provenance: RS-274 / ISO 6983 G41 / G42 / G40 linear engage / cancel
//! semantics and plane Euclidean segment-to-boundary and segment-to-arc
//! distance. Clean-room model; no vendor material consulted.

use std::f64::consts::TAU;

use crate::cl::{Move, MoveKind};
use crate::geo2d::{Point2, Region, segment_gap};
use crate::geometry::Point3;

use super::contour::{ContourParams, Lead, Side, air_side};
use super::contour_comp::{closest, refused_as};
use super::contour_comp_wear::{
    LATTICE_EPS, fmt_short, min_arc_radius, move_len, tighten_wear_limit, true_up_wear, wear_lead_min,
};
use super::contour_comp_wear_gap::{WallBound, wear_path_gap_limit};
use super::face::GenError;
use super::ring::dist;

/// Indices bounding one closed-contour pass inside a `PathBuilder`:
/// `pass_at..lead_at` are entry/approach moves, `lead_at..walk_at` the lead-in,
/// `walk_at..out_at` the cutting walk, and `out_at..` the lead-out.
#[derive(Clone, Copy)]
pub(super) struct PassSlice {
    pub pass_at: usize,
    pub lead_at: usize,
    pub walk_at: usize,
    pub out_at: usize,
}

fn xy(q: Point3) -> Point2 {
    Point2::new(q.x, q.y)
}

fn unit(a: Point2, b: Point2) -> Option<Point2> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx.hypot(dy);
    (l.is_finite() && l > 1e-12).then(|| Point2::new(dx / l, dy / l))
}

/// Distance, mm, the uncompensated cutter edge at `q` stands clear of
/// the cut wall (`center` is the part contour offset by `r + leave`).
/// Returns `0.0` when `q` is not strictly on the legal air side.
pub(super) fn g40_stand(center: &Region, inside: bool, q: Point2) -> f64 {
    if !(q.x.is_finite() && q.y.is_finite()) || center.contains(q) != inside {
        return 0.0;
    }
    closest(center, q).map_or(0.0, |(_, _, _, d)| d)
}

/// Exact distance, mm, a 2D segment `a -> b` stands clear of `center`'s
/// boundary, returning `0.0` when either end leaves the legal air side or
/// the segment crosses `center`.
pub(super) fn seg_g40_stand(center: &Region, inside: bool, a: Point2, b: Point2) -> f64 {
    if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
        return 0.0;
    }
    if center.contains(a) != inside || center.contains(b) != inside {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for l in center.loops() {
        let pts = l.points();
        let n = pts.len();
        for i in 0..n {
            let g = segment_gap(a, b, pts[i], pts[(i + 1) % n]);
            if g < best {
                best = g;
                if best == 0.0 {
                    return 0.0;
                }
            }
        }
    }
    if best.is_finite() { best } else { 0.0 }
}

/// Verify wall clearance (`>= min_ext`) at the G41 start, the G40 cancel end,
/// and every uncompensated non-rapid move of the pass before `first`
/// (`pass_at..first`, including Arc entries and Perpendicular extensions) and
/// after `last` (`last + 1..`), returning the tightest clearance found (#9911).
pub(super) fn check_closed_uncomp_moves(
    moves: &[Move],
    center: &Region,
    p: &ContourParams,
    pass_at: usize,
    first: usize,
    last: usize,
    min_ext: f64,
) -> Result<f64, GenError> {
    let inside = p.side == Side::Inside;
    let mut best = f64::INFINITY;
    let (m_in, m_out) = (&moves[first], &moves[last]);
    for (what, pt) in [("plunge before G41/G42", m_in.from), ("cancel end after G40", m_out.to)] {
        let q = xy(pt);
        let stand = g40_stand(center, inside, q);
        if stand + 1e-9 < min_ext {
            return Err(refused_as(
                p,
                format!(
                    "needs at least {min_ext:.3} mm wall clearance at the uncompensated {what} ({:.3}, {:.3}) - only {} mm is clear, so a positive wear value would cut the wall",
                    q.x, q.y, fmt_short(stand, min_ext)
                ),
            ));
        }
        best = best.min(stand);
    }
    let before = moves.get(pass_at..first).unwrap_or(&[]);
    let after = moves.get(last + 1..).unwrap_or(&[]);
    for (what, slice) in [("entry or lead move before G41/G42", before), ("move after G40", after)] {
        for m in slice {
            if m.kind == MoveKind::Rapid {
                continue;
            }
            let sag = if m.arc.is_some_and(|a| a.plane.is_xy()) { 0.001 } else { 0.0 };
            for (a, b) in m.chords(0.001) {
                let stand = (seg_g40_stand(center, inside, a, b) - sag).max(0.0);
                if stand + 1e-9 < min_ext {
                    return Err(refused_as(
                        p,
                        format!(
                            "needs at least {min_ext:.3} mm wall clearance on the uncompensated {what} ({:.3}, {:.3}) to ({:.3}, {:.3}) - only {} mm is clear, so a positive wear value would cut the wall",
                            a.x, a.y, b.x, b.y, fmt_short(stand, min_ext)
                        ),
                    ));
                }
                best = best.min(stand);
            }
        }
    }
    Ok(best)
}

#[derive(Clone, Copy)]
struct WallArc {
    a: Point2,
    b: Point2,
    c: Point2,
    r_c: f64,
    ccw: bool,
    r: f64,
    climb: bool,
}

fn point_wall_arc_dist(q: Point2, w: WallArc) -> f64 {
    let WallArc { a, b, c, r_c, ccw, r, climb } = w;
    let outward = ccw == climb;
    let r_w = if outward { r_c + r } else { (r_c - r).max(0.0) };
    let (ua, ub) = (Point2::new((a.x - c.x) / r_c, (a.y - c.y) / r_c), Point2::new((b.x - c.x) / r_c, (b.y - c.y) / r_c));
    let (wa, wb) = (Point2::new(c.x + ua.x * r_w, c.y + ua.y * r_w), Point2::new(c.x + ub.x * r_w, c.y + ub.y * r_w));
    let mut d = dist(q, wa).min(dist(q, wb));
    let (a0, a1, aq) = ((a.y - c.y).atan2(a.x - c.x), (b.y - c.y).atan2(b.x - c.x), (q.y - c.y).atan2(q.x - c.x));
    let sweep = if ccw { (a1 - a0).rem_euclid(TAU) } else { (a0 - a1).rem_euclid(TAU) };
    let rel = if ccw { (aq - a0).rem_euclid(TAU) } else { (a0 - aq).rem_euclid(TAU) };
    if rel <= sweep {
        let dq = dist(q, c);
        if outward && dq > r_w {
            return 0.0;
        }
        d = d.min((dq - r_w).abs());
    }
    d
}

fn seg_wall_arc_dist(qa: Point2, qb: Point2, w: WallArc) -> f64 {
    let WallArc { a, b, c, r_c, ccw, r, climb } = w;
    let outward = ccw == climb;
    let r_w = if outward { r_c + r } else { (r_c - r).max(0.0) };
    let (dx, dy) = (qb.x - qa.x, qb.y - qa.y);
    let len2 = dx * dx + dy * dy;
    let foot = |p: Point2| {
        let t = if len2 > 1e-18 { (((p.x - qa.x) * dx + (p.y - qa.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
        Point2::new(qa.x + dx * t, qa.y + dy * t)
    };
    let (ua, ub) = (Point2::new((a.x - c.x) / r_c, (a.y - c.y) / r_c), Point2::new((b.x - c.x) / r_c, (b.y - c.y) / r_c));
    let (wa, wb) = (Point2::new(c.x + ua.x * r_w, c.y + ua.y * r_w), Point2::new(c.x + ub.x * r_w, c.y + ub.y * r_w));
    let (a0, a1) = ((a.y - c.y).atan2(a.x - c.x), (b.y - c.y).atan2(b.x - c.x));
    let sweep = if ccw { (a1 - a0).rem_euclid(TAU) } else { (a0 - a1).rem_euclid(TAU) };
    if len2 > 1e-18 {
        let (fx, fy) = (qa.x - c.x, qa.y - c.y);
        let bq = 2.0 * (fx * dx + fy * dy);
        let disc = bq * bq - 4.0 * len2 * (fx * fx + fy * fy - r_w * r_w);
        if disc >= 0.0 {
            let sd = disc.sqrt();
            for t in [(-bq - sd) / (2.0 * len2), (-bq + sd) / (2.0 * len2)] {
                if (0.0..=1.0).contains(&t) {
                    let hit = Point2::new(qa.x + dx * t, qa.y + dy * t);
                    let ah = (hit.y - c.y).atan2(hit.x - c.x);
                    let rel = if ccw { (ah - a0).rem_euclid(TAU) } else { (a0 - ah).rem_euclid(TAU) };
                    if rel <= sweep + 1e-9 {
                        return 0.0;
                    }
                }
            }
        }
    }
    [qa, qb, foot(c), foot(wa), foot(wb)]
        .into_iter()
        .map(|q| point_wall_arc_dist(q, w))
        .fold(f64::INFINITY, f64::min)
}

/// Distance, mm, an uncompensated G40 stand point `q` on an open contour
/// clears the cut wall (`wall` when supplied, otherwise reconstructed `r`
/// to the material side of `walk`) (#9911).
pub(super) fn open_g40_stand(q: Point2, wall: Option<&[Point2]>, walk: &[Move], r: f64, climb: bool) -> f64 {
    open_seg_stand(q, q, wall, walk, r, climb)
}

/// Distance, mm, an uncompensated segment `qa -> qb` on an open contour
/// clears the cut wall (#9911).
pub(super) fn open_seg_stand(qa: Point2, qb: Point2, wall: Option<&[Point2]>, walk: &[Move], r: f64, climb: bool) -> f64 {
    if !(qa.x.is_finite() && qa.y.is_finite() && qb.x.is_finite() && qb.y.is_finite()) {
        return 0.0;
    }
    if let Some(pts) = wall
        && pts.len() >= 2
    {
        let d = pts.windows(2).map(|w| segment_gap(qa, qb, w[0], w[1])).fold(f64::INFINITY, f64::min);
        return (d - r).max(0.0);
    }
    let mut best = f64::INFINITY;
    for m in walk {
        let (a, b) = (xy(m.from), xy(m.to));
        if let Some(arc) = m.arc {
            let r_c = dist(a, arc.center);
            if !(r_c.is_finite() && r_c > 1e-9) {
                continue;
            }
            best = best.min(seg_wall_arc_dist(qa, qb, WallArc { a, b, c: arc.center, r_c, ccw: arc.ccw, r, climb }));
        } else if let Some(u) = unit(a, b) {
            let air = air_side(u, climb);
            let (wa, wb) = (Point2::new(a.x - air.x * r, a.y - air.y * r), Point2::new(b.x - air.x * r, b.y - air.y * r));
            best = best.min(segment_gap(qa, qb, wa, wb));
        }
    }
    if best.is_finite() { (best - r).max(0.0) } else { 0.0 }
}

/// Validate a newly enabled short-extension wear Arc span on an open contour:
/// checks lead arc radii, G40 wall clearance on both span ends and every
/// uncompensated pre-G41 / post-G40 move of the pass, runs bounded cleanup /
/// tangent true-up, and tightens `wear_limit` with wall arcs, corner steps,
/// and opposing-wall free width (#9911).
#[allow(clippy::too_many_arguments)]
pub(super) fn check_open_wear_short_span(
    moves: &[Move],
    p: &ContourParams,
    wall: Option<&[Point2]>,
    lead_at: usize,
    first: usize,
    walk_at: usize,
    out_at: usize,
    last: usize,
    out_end: usize,
    short: (bool, bool),
    need: (f64, f64),
    wear_limit: &mut Option<f64>,
) -> Result<Vec<Move>, GenError> {
    let r = p.tool_diameter * 0.5;
    let arc_need = wear_lead_min(p);
    let (m_in, m_out, s_c) = (&moves[first], &moves[last], xy(moves[walk_at].from));
    let mut span_limit = move_len(m_in).min(move_len(m_out));
    for (end, is_short, idx) in [("in", short.0, first + 1), ("out", short.1, last - 1)] {
        if !is_short {
            continue;
        }
        let rad = moves.get(idx).and_then(|m| m.arc.map(|a| dist(xy(m.from), a.center)));
        if rad.is_none_or(|rad| !rad.is_finite() || rad + LATTICE_EPS < arc_need) {
            return Err(refused_as(
                p,
                format!(
                    "needs an arc lead-{end} radius of at least {arc_need:.3} mm at ({:.3}, {:.3}) - got {} mm",
                    s_c.x, s_c.y, fmt_short(rad.unwrap_or(0.0), arc_need)
                ),
            ));
        }
        span_limit = span_limit.min(rad.unwrap_or(0.0));
    }
    let walk = &moves[walk_at..out_at];
    for (what, pt) in [("plunge before G41/G42", m_in.from), ("cancel end after G40", m_out.to)] {
        let q = xy(pt);
        let stand = open_g40_stand(q, wall, walk, r, p.climb);
        if stand + 1e-9 < arc_need {
            return Err(refused_as(
                p,
                format!(
                    "needs at least {arc_need:.3} mm wall clearance at the uncompensated {what} ({:.3}, {:.3}) - only {} mm is clear, so a positive wear value would cut the wall",
                    q.x, q.y, fmt_short(stand, arc_need)
                ),
            ));
        }
        span_limit = span_limit.min(stand);
    }
    let before = moves.get(lead_at..first).unwrap_or(&[]);
    let after = moves.get(last + 1..out_end).unwrap_or(&[]);
    for (what, slice) in [("move before G41/G42", before), ("move after G40", after)] {
        for m in slice {
            if m.kind == MoveKind::Rapid {
                continue;
            }
            let sag = if m.arc.is_some_and(|a| a.plane.is_xy()) { 0.001 } else { 0.0 };
            for (a, b) in m.chords(0.001) {
                let stand = (open_seg_stand(a, b, wall, walk, r, p.climb) - sag).max(0.0);
                if stand + 1e-9 < arc_need {
                    return Err(refused_as(
                        p,
                        format!(
                            "needs at least {arc_need:.3} mm wall clearance on the uncompensated {what} ({:.3}, {:.3}) to ({:.3}, {:.3}) - only {} mm is clear, so a positive wear value would cut the wall",
                            a.x, a.y, b.x, b.y, fmt_short(stand, arc_need)
                        ),
                    ));
                }
                span_limit = span_limit.min(stand);
            }
        }
    }
    let has_arc = |lead: Lead| matches!(lead, Lead::Arc { .. } | Lead::Tangential { .. });
    let arcs = (has_arc(p.lead), has_arc(p.lead_out_shape()));
    let prog = true_up_wear(&moves[first..=last], p.tolerance, arcs, need, arc_need);
    if let (Some(p0), Some(p1)) = (prog.first(), prog.last()) {
        span_limit = span_limit.min(move_len(p0)).min(move_len(p1));
    }
    span_limit = span_limit.min(min_arc_radius(&prog));
    span_limit = wear_path_gap_limit(&prog, arcs, p.climb, span_limit, WallBound::Open { wall, walk, r, climb: p.climb });
    tighten_wear_limit(wear_limit, span_limit);
    Ok(prog)
}
