//! Opposing-wall free-width and sharp-corner block-reversal wear-register
//! limit bounds for wear cutter compensation on straight-then-arc leads (#9911).
//!
//! Provenance: 2D parallel-offset corner-trim (`D * tan(turn / 2)`) and
//! Euclidean opposing-wall free-width half-gap geometry. Clean-room model;
//! no vendor material consulted.

use std::f64::consts::{PI, TAU};

use crate::cl::Move;
use crate::geo2d::{Point2, Region, segment_gap};
use crate::geometry::Point3;

use super::contour::air_side;
use super::contour_comp_wear::move_len;
use super::ring::dist;

/// Wall geometry against which a wear-compensated walk is checked for
/// opposing-wall free width.
pub(super) enum WallBound<'a> {
    Closed { center: &'a Region, inside: bool },
    Open { wall: Option<&'a [Point2]>, walk: &'a [Move], r: f64, climb: bool },
}

fn xy(q: Point3) -> Point2 {
    Point2::new(q.x, q.y)
}

fn left(v: Point2) -> Point2 {
    Point2::new(-v.y, v.x)
}

fn right(v: Point2) -> Point2 {
    Point2::new(v.y, -v.x)
}

fn dot(a: Point2, b: Point2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn cross(a: Point2, b: Point2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn unit(a: Point2, b: Point2) -> Option<Point2> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx.hypot(dy);
    (l.is_finite() && l > 1e-12).then(|| Point2::new(dx / l, dy / l))
}

fn move_tangent(m: &Move, at_start: bool) -> Option<Point2> {
    let (a, b) = (xy(m.from), xy(m.to));
    match m.arc {
        None => unit(a, b),
        Some(arc) => {
            let q = if at_start { a } else { b };
            unit(arc.center, q).map(|u| if arc.ccw { left(u) } else { right(u) })
        }
    }
}

fn open_wall_edges(wall: Option<&[Point2]>, walk: &[Move], r: f64, climb: bool) -> Vec<(Point2, Point2, Point2)> {
    let mut out = Vec::new();
    if let Some(pts) = wall {
        for w in pts.windows(2) {
            if let Some(u) = unit(w[0], w[1]) {
                out.push((w[0], w[1], left(u)));
            }
        }
        return out;
    }
    for m in walk {
        let (a, b) = (xy(m.from), xy(m.to));
        if let Some(arc) = m.arc {
            let r_c = dist(a, arc.center);
            if !(r_c.is_finite() && r_c > 1e-9) {
                continue;
            }
            let outward = arc.ccw == climb;
            let r_w = if outward { r_c + r } else { (r_c - r).max(0.0) };
            let a0 = (a.y - arc.center.y).atan2(a.x - arc.center.x);
            let a1 = (b.y - arc.center.y).atan2(b.x - arc.center.x);
            let sweep = if arc.ccw { (a1 - a0).rem_euclid(TAU) } else { (a0 - a1).rem_euclid(TAU) };
            let steps = ((sweep / 0.1).ceil() as usize).clamp(1, 64);
            let dir = if arc.ccw { 1.0 } else { -1.0 };
            for i in 0..steps {
                let t0 = a0 + dir * sweep * (i as f64 / steps as f64);
                let t1 = a0 + dir * sweep * ((i + 1) as f64 / steps as f64);
                let p0 = Point2::new(arc.center.x + r_w * t0.cos(), arc.center.y + r_w * t0.sin());
                let p1 = Point2::new(arc.center.x + r_w * t1.cos(), arc.center.y + r_w * t1.sin());
                let tm = 0.5 * (t0 + t1);
                let ur = Point2::new(tm.cos(), tm.sin());
                let en = if outward { Point2::new(-ur.x, -ur.y) } else { ur };
                out.push((p0, p1, en));
            }
        } else if let Some(u) = unit(a, b) {
            let air = air_side(u, climb);
            let (wa, wb) = (Point2::new(a.x - air.x * r, a.y - air.y * r), Point2::new(b.x - air.x * r, b.y - air.y * r));
            out.push((wa, wb, air));
        }
    }
    out
}

/// Tighten `cap` by (1) sharp-corner block-reversal limits along the wall
/// portion of `programmed` and (2) opposing-wall free width across air
/// (half-gap `g / 2`), so two close bosses, narrow slots, or narrow U arms
/// never advertise a wear limit that cuts an opposing wall or reverses a
/// compensated block (#9911).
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
    if w0 >= w1 {
        return cap;
    }
    let wall_moves = &programmed[w0..w1];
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
    let open_edges = match bound {
        WallBound::Open { wall, walk, r, climb: oc } => open_wall_edges(wall, walk, r, oc),
        WallBound::Closed { .. } => Vec::new(),
    };
    let clears = |d: f64| -> bool {
        let check_chord = |pa: Point2, pb: Point2, n: Point2, is_arc: bool| -> bool {
            let slack = if is_arc { 5e-4 } else { 1e-4 };
            match bound {
                WallBound::Closed { center, inside } => {
                    let mid = Point2::new(0.5 * (pa.x + pb.x), 0.5 * (pa.y + pb.y));
                    if center.contains(pa) != inside || center.contains(pb) != inside || center.contains(mid) != inside {
                        return false;
                    }
                    for l in center.loops() {
                        let pts = l.points();
                        let npts = pts.len();
                        for i in 0..npts {
                            let (c, e) = (pts[i], pts[(i + 1) % npts]);
                            let Some(eu) = unit(c, e) else { continue };
                            let en = if inside { left(eu) } else { right(eu) };
                            if dot(en, n) > 0.5 {
                                continue;
                            }
                            if segment_gap(pa, pb, c, e) + slack < d {
                                return false;
                            }
                        }
                    }
                    true
                }
                WallBound::Open { r, .. } => {
                    for &(wa, wb, en) in &open_edges {
                        if dot(en, n) > 0.5 {
                            continue;
                        }
                        if segment_gap(pa, pb, wa, wb) + slack < r + d {
                            return false;
                        }
                    }
                    true
                }
            }
        };
        for (k, mv) in wall_moves.iter().enumerate() {
            let (a, b) = (xy(mv.from), xy(mv.to));
            if let Some(arc) = mv.arc {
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
                if r_new <= 1e-6 {
                    let mid_a = a0 + dir * 0.5 * sweep;
                    let n = Point2::new(-mid_a.cos(), -mid_a.sin());
                    if !check_chord(arc.center, arc.center, n, true) {
                        return false;
                    }
                    continue;
                }
                let ta = (d * (pos_turn[k] * 0.5).tan()) / r_new;
                let tb = (d * (pos_turn[k + 1] * 0.5).tan()) / r_new;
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
                    let tm = 0.5 * (t0 + t1);
                    let ur = Point2::new(tm.cos(), tm.sin());
                    let n = if inward_arc { Point2::new(-ur.x, -ur.y) } else { ur };
                    if !check_chord(pa, pb, n, true) {
                        return false;
                    }
                }
            } else if let Some(u) = unit(a, b) {
                let len = dist(a, b);
                let ta = d * (pos_turn[k] * 0.5).tan();
                let tb = d * (pos_turn[k + 1] * 0.5).tan();
                if ta + tb >= len - 1e-9 {
                    return false;
                }
                let n = air_side(u, climb);
                let pa = Point2::new(a.x + n.x * d + u.x * ta, a.y + n.y * d + u.y * ta);
                let pb = Point2::new(b.x + n.x * d - u.x * tb, b.y + n.y * d - u.y * tb);
                if !check_chord(pa, pb, n, false) {
                    return false;
                }
            }
        }
        true
    };
    if clears(limit) {
        return limit;
    }
    let (mut lo, mut hi) = (0.0, limit);
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if clears(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}
