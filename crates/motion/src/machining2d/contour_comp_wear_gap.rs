//! Opposing-wall free-width, G41/G40 lead-block clearance, sharp-corner
//! block-reversal, and multi-chain wear-register limit bounds (#9911).
//!
//! Provenance: RS-274 / ISO 6983 G41 / G42 / G40 linear engage / cancel
//! transition geometry, 2D parallel-offset corner-trim (`D * tan(turn / 2)`),
//! and BVH-accelerated opposing-wall free-width checks. Clean-room model;
//! no vendor material consulted.

use std::f64::consts::{PI, TAU};

use crate::cl::{CompSide, Move, MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;

use super::contour::air_side;
use super::contour_chain_room::SidedWall;
use super::contour_comp_wear::{POST_ROUND_MARGIN, move_len, note_wear_limit, parse_wear_limit_note};
use super::contour_comp_wear_bvh::{SkipRule, WallBvh};
use super::ring::dist;

/// Wall geometry against which a wear-compensated span is checked for
/// lead clearance and opposing-wall free width.
pub(super) enum WallBound<'a> {
    Closed { center: &'a Region, inside: bool, tol: f64 },
    Open { wall: Option<&'a [Point2]>, walk: &'a [Move], r: f64, climb: bool },
}

#[derive(Clone, Copy)]
enum ArcSkip {
    None,
    OwnWall,
    Seam(SkipRule),
}

fn xy(q: Point3) -> Point2 { Point2::new(q.x, q.y) }
fn left(v: Point2) -> Point2 { Point2::new(-v.y, v.x) }
fn right(v: Point2) -> Point2 { Point2::new(v.y, -v.x) }
fn dot(a: Point2, b: Point2) -> f64 { a.x * b.x + a.y * b.y }
fn cross(a: Point2, b: Point2) -> f64 { a.x * b.y - a.y * b.x }

fn unit(a: Point2, b: Point2) -> Option<Point2> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx.hypot(dy);
    (l.is_finite() && l > 1e-12).then(|| Point2::new(dx / l, dy / l))
}

fn move_tangent(m: &Move, at_start: bool) -> Option<Point2> {
    let (a, b) = (xy(m.from), xy(m.to));
    match m.arc {
        None => unit(a, b),
        Some(arc) => unit(arc.center, if at_start { a } else { b })
            .map(|u| if arc.ccw { left(u) } else { right(u) }),
    }
}

/// Check an offset XY arc move against `bvh` under [`ArcSkip`].
fn check_offset_arc(
    bvh: &WallBvh,
    mv: &Move,
    climb: bool,
    d: f64,
    base_r: f64,
    turns: (f64, f64),
    skip: ArcSkip,
) -> bool {
    let Some(arc) = mv.arc else { return true };
    let (a, b) = (xy(mv.from), xy(mv.to));
    let r_arc = dist(a, arc.center);
    let inward_arc = arc.ccw == climb;
    let r_new = if inward_arc { r_arc - d } else { r_arc + d };
    if !r_new.is_finite() || r_new < -1e-6 {
        return false;
    }
    let a0 = (a.y - arc.center.y).atan2(a.x - arc.center.x);
    let a1 = (b.y - arc.center.y).atan2(b.x - arc.center.x);
    let sweep = if arc.ccw { (a1 - a0).rem_euclid(TAU) } else { (a0 - a1).rem_euclid(TAU) };
    let dir = if arc.ccw { 1.0 } else { -1.0 };
    let need = (base_r + d - 5e-4).max(0.0);
    let rule_at = |tm: f64| match skip {
        ArcSkip::None => SkipRule::None,
        ArcSkip::Seam(r) => r,
        ArcSkip::OwnWall => {
            let ur = Point2::new(tm.cos(), tm.sin());
            SkipRule::SameNormal(if inward_arc { Point2::new(-ur.x, -ur.y) } else { ur })
        }
    };
    if r_new <= 1e-6 {
        return bvh.clears_seg(arc.center, arc.center, rule_at(a0 + dir * 0.5 * sweep), need);
    }
    let ta = (d * (turns.0 * 0.5).tan()) / r_new;
    let tb = (d * (turns.1 * 0.5).tan()) / r_new;
    if ta + tb >= sweep {
        return false;
    }
    let s0 = a0 + dir * ta;
    let rem = sweep - ta - tb;
    let steps = ((rem / 0.1).ceil() as usize).clamp(1, 64);
    for i in 0..steps {
        let t0 = s0 + dir * rem * (i as f64 / steps as f64);
        let t1 = s0 + dir * rem * ((i + 1) as f64 / steps as f64);
        let pa = Point2::new(arc.center.x + r_new * t0.cos(), arc.center.y + r_new * t0.sin());
        let pb = Point2::new(arc.center.x + r_new * t1.cos(), arc.center.y + r_new * t1.sin());
        if !bvh.clears_seg(pa, pb, rule_at(0.5 * (t0 + t1)), need) {
            return false;
        }
    }
    true
}

/// Check the full compensated span (G41 engage straight from programmed start
/// to offset end, lead-in arc, wall moves, lead-out arc, and G40 cancel
/// straight from offset start to programmed end) against `bvh` at wear `+d`.
#[allow(clippy::too_many_arguments)]
fn span_clears_bvh(
    programmed: &[Move],
    arcs: (bool, bool),
    climb: bool,
    pos_turn: &[f64],
    bvh: &WallBvh,
    base_r: f64,
    seam_tol: Option<f64>,
    d: f64,
) -> bool {
    let n = programmed.len();
    if n < 2 {
        return true;
    }
    let need_lead = (base_r + d - 5e-4).max(0.0);
    // G41/G42 straight engage block: ramps from programmed start to offset end.
    if let Some(t_next) = move_tangent(&programmed[1], true) {
        let n_next = air_side(t_next, climb);
        let (p0, p1_raw) = (xy(programmed[0].from), xy(programmed[0].to));
        let p1 = Point2::new(p1_raw.x + n_next.x * d, p1_raw.y + n_next.y * d);
        let skip = match seam_tol {
            Some(tol) if !arcs.0 => SkipRule::AtSeam { pt: p1_raw, n: n_next, tol },
            _ => SkipRule::None,
        };
        if !bvh.clears_seg(p0, p1, skip, need_lead) {
            return false;
        }
    }
    // G40 straight cancel block: withdraws from offset start to programmed end.
    if let Some(t_prev) = move_tangent(&programmed[n - 2], false) {
        let n_prev = air_side(t_prev, climb);
        let (p0_raw, p1) = (xy(programmed[n - 1].from), xy(programmed[n - 1].to));
        let p0 = Point2::new(p0_raw.x + n_prev.x * d, p0_raw.y + n_prev.y * d);
        let skip = match seam_tol {
            Some(tol) if !arcs.1 => SkipRule::AtSeam { pt: p0_raw, n: n_prev, tol },
            _ => SkipRule::None,
        };
        if !bvh.clears_seg(p0, p1, skip, need_lead) {
            return false;
        }
    }
    // Lead-in and lead-out arcs (checked against every edge except own-wall seam chords).
    if arcs.0 && n >= 3 {
        let skip = seam_tol
            .and_then(|tol| move_tangent(&programmed[1], false).map(|t| SkipRule::AtSeam { pt: xy(programmed[1].to), n: air_side(t, climb), tol }))
            .map_or(ArcSkip::None, ArcSkip::Seam);
        if !check_offset_arc(bvh, &programmed[1], climb, d, base_r, (0.0, 0.0), skip) {
            return false;
        }
    }
    if arcs.1 && n >= 3 {
        let skip = seam_tol
            .and_then(|tol| move_tangent(&programmed[n - 2], true).map(|t| SkipRule::AtSeam { pt: xy(programmed[n - 2].from), n: air_side(t, climb), tol }))
            .map_or(ArcSkip::None, ArcSkip::Seam);
        if !check_offset_arc(bvh, &programmed[n - 2], climb, d, base_r, (0.0, 0.0), skip) {
            return false;
        }
    }
    let w0 = if arcs.0 { 2 } else { 1 };
    let w1 = n.saturating_sub(if arcs.1 { 2 } else { 1 });
    if w0 >= w1 {
        return true;
    }
    let wall_moves = &programmed[w0..w1];
    let need_line = (base_r + d - 1e-4).max(0.0);
    let own = seam_tol.is_some();
    let arc_skip = if own { ArcSkip::OwnWall } else { ArcSkip::None };
    for (k, mv) in wall_moves.iter().enumerate() {
        if mv.arc.is_some() {
            if !check_offset_arc(bvh, mv, climb, d, base_r, (pos_turn[k], pos_turn[k + 1]), arc_skip) {
                return false;
            }
        } else if let Some(u) = unit(xy(mv.from), xy(mv.to)) {
            let (a, b) = (xy(mv.from), xy(mv.to));
            let len = dist(a, b);
            let ta = (d * (pos_turn[k] * 0.5).tan()).min(0.5 * len);
            let tb = (d * (pos_turn[k + 1] * 0.5).tan()).min(0.5 * len);
            let air = air_side(u, climb);
            let pa = Point2::new(a.x + air.x * d + u.x * ta, a.y + air.y * d + u.y * ta);
            let pb = Point2::new(b.x + air.x * d - u.x * tb, b.y + air.y * d - u.y * tb);
            let skip = if own { SkipRule::SameNormal(air) } else { SkipRule::None };
            if !bvh.clears_seg(pa, pb, skip, need_line) {
                return false;
            }
        }
    }
    true
}

fn corner_turns(wall_moves: &[Move], climb: bool) -> (Vec<f64>, Vec<f64>) {
    let m = wall_moves.len();
    let (mut pos_turn, mut neg_turn) = (vec![0.0; m + 1], vec![0.0; m + 1]);
    for k in 1..m {
        if let (Some(tp), Some(tc)) = (move_tangent(&wall_moves[k - 1], false), move_tangent(&wall_moves[k], true)) {
            let ang = cross(tp, tc).atan2(dot(tp, tc));
            let inward = if climb { ang } else { -ang };
            if inward > 1e-3 {
                pos_turn[k] = inward.min(PI - 1e-6);
            } else if -inward > 1e-3 {
                neg_turn[k] = (-inward).min(PI - 1e-6);
            }
        }
    }
    (pos_turn, neg_turn)
}

/// Tighten `cap` by (1) sharp-corner block-reversal limits along the wall
/// portion of `programmed` and (2) BVH-accelerated wall clearance across the
/// full compensated span — `G41`/`G40` engage/cancel straights, lead arcs,
/// and wall moves — so ribs, pins, islands, opposing walls, and narrow U arms
/// never advertise a wear limit that cuts a wall or reverses a block (#9911).
pub(super) fn wear_path_gap_limit(
    programmed: &[Move],
    arcs: (bool, bool),
    climb: bool,
    cap: f64,
    bound: WallBound<'_>,
) -> f64 {
    if !(cap.is_finite() && cap > 0.0) {
        return 0.0;
    }
    let w0 = if arcs.0 { 2 } else { 1 };
    let w1 = programmed.len().saturating_sub(if arcs.1 { 2 } else { 1 });
    let wall_moves = if w0 < w1 { &programmed[w0..w1] } else { &[] };
    let (pos_turn, neg_turn) = corner_turns(wall_moves, climb);
    let mut limit = cap;
    for (k, mv) in wall_moves.iter().enumerate() {
        if mv.arc.is_none() {
            let len = move_len(mv);
            let pos_den = (pos_turn[k] * 0.5).tan() + (pos_turn[k + 1] * 0.5).tan();
            if pos_den > 1e-6 {
                limit = limit.min(len / pos_den);
            }
            let neg_den = (neg_turn[k] * 0.5).tan() + (neg_turn[k + 1] * 0.5).tan();
            if neg_den > 1e-6 {
                limit = limit.min(len / neg_den);
            }
        }
    }
    if !(limit.is_finite() && limit > 0.0) {
        return 0.0;
    }
    let (bvh, base_r, seam_tol) = match bound {
        WallBound::Closed { center, inside, tol } => {
            (WallBvh::from_closed(center, inside), 0.0, (2.0 * tol + 0.005).max(0.015))
        }
        WallBound::Open { wall, walk, r, climb: oc } => (WallBvh::from_open(wall, walk, r, oc), r, 0.015),
    };
    if bvh.is_empty() || span_clears_bvh(programmed, arcs, climb, &pos_turn, &bvh, base_r, Some(seam_tol), limit) {
        return limit;
    }
    let (mut lo, mut hi) = (0.0, limit);
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if span_clears_bvh(programmed, arcs, climb, &pos_turn, &bvh, base_r, Some(seam_tol), mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Tighten any stated wear-register limit note in `path.notes` against every
/// OTHER selected wall in `walls` (excluding `self_label` when given) so a
/// multi-chain operation never advertises a wear limit that cuts a neighbouring
/// selected chain (#9911). No-op when `path` carries no wear-limit note.
pub fn tighten_wear_limit_against_walls(
    path: &mut Toolpath,
    walls: &[SidedWall],
    self_label: Option<&str>,
    distance: f64,
    top: f64,
) {
    let Some(cur_stated) = parse_wear_limit_note(&path.notes) else {
        return;
    };
    let bvh = WallBvh::from_sided_walls(walls, self_label);
    if bvh.is_empty() {
        return;
    }
    let cap = cur_stated + POST_ROUND_MARGIN;
    let span_data: Vec<_> = path
        .comps
        .iter()
        .filter(|s| s.wear && s.programmed.len() >= 2)
        .map(|s| {
            let climb = s.side == CompSide::Left;
            let body = if s.programmed.len() > 2 { &s.programmed[1..s.programmed.len() - 1] } else { &[] };
            let (pos_turn, _) = corner_turns(body, climb);
            (&s.programmed, climb, pos_turn)
        })
        .collect();
    let uncomp_segs: Vec<(Point2, Point2)> = path
        .moves
        .iter()
        .enumerate()
        .filter(|(i, m)| m.kind != MoveKind::Rapid && !path.comps.iter().any(|s| (s.first..=s.last).contains(i)))
        .flat_map(|(_, m)| {
            m.segments3(0.001)
                .into_iter()
                .filter(|(a, b)| a.z.min(b.z) <= top + 1e-6)
                .map(|(a, b)| (xy(a), xy(b)))
        })
        .collect();
    let clears = |d: f64| -> bool {
        let need_u = (distance + d - 1e-4).max(0.0);
        if uncomp_segs.iter().any(|&(a, b)| !bvh.clears_seg(a, b, SkipRule::None, need_u)) {
            return false;
        }
        span_data
            .iter()
            .all(|(prog, climb, pt)| span_clears_bvh(prog, (false, false), *climb, pt, &bvh, distance, None, d))
    };
    if clears(cap) {
        return;
    }
    let (mut lo, mut hi) = (0.0, cap);
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if clears(mid) { lo = mid; } else { hi = mid; }
    }
    note_wear_limit(&mut path.notes, Some(lo));
}

#[cfg(test)]
#[path = "contour_comp_wear_gap_tests.rs"]
mod tests;