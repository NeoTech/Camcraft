//! The laws of the moves of a V2 Thread (#4890), read off the finished path of
//! one feature: where each tooth crest is in the wall, it is on the groove that
//! the hand and the lead of the thread give; no crest is past the depth of the
//! thread, and no tip is below the floor; only feed arcs cut; no rapid is below
//! the top of the feature; and each turn of the groove is cut to its full
//! depth. The contact angle of the tool is read off the same moves.
//! Provenance: our own design record `docs/decisions/4890-v2-thread.md`;
//! elementary geometry of the circle and the helix.

use std::f64::consts::TAU;

use super::super::super::face::GenError;
use super::super::{ThreadHole, ThreadParams};
use super::refuse;
use crate::cl::{Move, MoveKind, ThreadHand, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// The rounding (mm) of the points of a path, with room for a sum of two.
pub(super) const ROUND: f64 = 1e-5;
/// The most (mm) that a tooth may stand off its groove along the axis.
pub(super) const OFF_GROOVE: f64 = 0.005;
/// The points of an arc that are read, for each turn of it.
const READS: f64 = 96.0;
/// The angles about the axis at which the length of the thread is read. The
/// half step keeps them off the joints of the arcs.
const SIDES: u32 = 24;
/// The points of the rim, and the way between two places of the tool as a part
/// of the smaller one of its radius and the radius of its circle, of the
/// contact reader. The marks between two places read as contact.
const RIM: u32 = 180;
const WAY: f64 = 1.0 / 60.0;
/// A rim point nearer than this (mm) to a cut wall is not a contact.
const SKIN: f64 = 1e-4;

/// The angle that `m` turns about its centre: + is counter-clockwise.
fn turn(m: &Move) -> f64 {
    let Some(a) = m.arc else { return 0.0 };
    let angle = |q: Point3| (q.y - a.center.y).atan2(q.x - a.center.x);
    let ccw = (angle(m.to) - angle(m.from)).rem_euclid(TAU);
    if a.ccw { ccw } else { ccw - TAU }
}

/// The place of the tool at the part `t` of the move.
fn place(m: &Move, turn: f64, t: f64) -> Point3 {
    let z = m.from.z + (m.to.z - m.from.z) * t;
    match m.arc {
        Some(a) => {
            let (s, c) = (turn * t).sin_cos();
            let (dx, dy) = (m.from.x - a.center.x, m.from.y - a.center.y);
            Point3::new(a.center.x + dx * c - dy * s, a.center.y + dx * s + dy * c, z)
        }
        None => Point3::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t, z),
    }
}

/// How deep the crest of a tool at `q` is in the wall of the feature.
fn depth_at(p: &ThreadParams, x: &ThreadHole, q: Point3) -> f64 {
    let (far, r) = ((q.x - x.xy.x).hypot(q.y - x.xy.y), 0.5 * p.tool_diameter);
    if p.external { x.radius - (far - r) } else { far + r - x.radius }
}

/// The distance from `v` to the nearest multiple of `step`.
fn off(v: f64, step: f64) -> f64 {
    (v - (v / step).round() * step).abs()
}

fn round_the_axis(m: &Move, x: &ThreadHole) -> bool {
    m.arc.is_some_and(|a| (a.center.x - x.xy.x).hypot(a.center.y - x.xy.y) < ROUND)
}

/// Refuses the path of the feature `x` when one of the laws does not hold.
pub(super) fn holds(path: &Toolpath, p: &ThreadParams, x: &ThreadHole, floor: f64) -> Result<(), GenError> {
    let full = p.depth() - p.passes.allowance;
    // The groove: a right-hand thread rises counter-clockwise. The starts
    // are one pitch apart, so each height is read against the pitch.
    let slope = p.lead() / TAU * if p.hand == ThreadHand::Right { 1.0 } else { -1.0 };
    let at = |what: &str, q: Point3| Err(refuse(&format!("is refused: {what} at X{:.3} Y{:.3} Z{:.3}", q.x, q.y, q.z)));
    let mut groove: Option<f64> = None;
    for m in &path.moves {
        let turn = turn(m);
        if m.from.z.min(m.to.z) < floor - ROUND {
            return at("the tip goes below the floor of the thread", m.to);
        }
        if m.kind == MoveKind::Rapid && m.from.z.min(m.to.z) < x.top_z - ROUND {
            return at("a rapid goes below the top of the thread", m.to);
        }
        if m.from.z.min(m.to.z) >= x.top_z - ROUND {
            continue; // the tip, the lowest point of the tool, stays over the wall
        }
        let n = if m.arc.is_some() { (turn.abs() / TAU * READS).ceil().max(2.0) } else { 32.0 };
        for i in 0..=n as u32 {
            let q = place(m, turn, f64::from(i) / n);
            let deep = depth_at(p, x, q);
            if !deep.is_finite() || deep > full + ROUND {
                return at("a tooth goes past the depth of the thread", q);
            }
            if deep <= ROUND {
                continue;
            }
            if m.kind != MoveKind::Feed || m.arc.is_none() {
                return at("a straight move cuts the wall", q);
            }
            let z = q.z - slope * (q.y - x.xy.y).atan2(q.x - x.xy.x);
            if off(z - *groove.get_or_insert(z), p.pitch) > OFF_GROOVE {
                return at("a tooth leaves its groove", q);
            }
        }
    }
    whole(path, p, x, floor, full)
}

/// The groove is cut to `full` depth from one turn above the floor to the top.
fn whole(path: &Toolpath, p: &ThreadParams, x: &ThreadHole, floor: f64, full: f64) -> Result<(), GenError> {
    let deep = |m: &&Move| round_the_axis(m, x) && depth_at(p, x, m.from) >= full - ROUND && depth_at(p, x, m.to) >= full - ROUND;
    let arcs: Vec<&Move> = path.moves.iter().filter(deep).collect();
    for i in 0..SIDES {
        let side = TAU * (f64::from(i) + 0.5) / f64::from(SIDES);
        let mut crests = Vec::new();
        for m in &arcs {
            let turn = turn(m);
            let from = (m.from.y - x.xy.y).atan2(m.from.x - x.xy.x);
            let to = if turn >= 0.0 { (side - from).rem_euclid(TAU) } else { -(from - side).rem_euclid(TAU) };
            if turn != 0.0 && to.abs() <= turn.abs() {
                let tip = m.from.z + (m.to.z - m.from.z) * to / turn;
                crests.extend((0..p.rows).map(|j| tip + f64::from(j) * p.pitch));
            }
        }
        crests.sort_by(f64::total_cmp);
        // The arc in takes at most a quarter of a lead above the floor.
        let low = floor + 0.25 * p.lead() + p.pitch + OFF_GROOVE;
        let ends = crests.first().is_some_and(|z| *z <= low) && crests.last().is_some_and(|z| *z >= x.top_z - p.pitch - OFF_GROOVE);
        if !ends || crests.windows(2).any(|w| w[1] - w[0] > p.pitch + OFF_GROOVE) {
            return Err(refuse(&format!("is refused: a part of the thread at X{:.3} Y{:.3} is not cut to its depth", x.xy.x, x.xy.y)));
        }
    }
    Ok(())
}

/// The largest contact angle (degrees) of the tool on the arcs in, and in the
/// cut after them. Each new depth is read one time, on the wall that the
/// depth before it left. A reader of a flat stock does not fit here: the turn
/// of the helix before is one pitch away and clears nothing at the height of
/// the tooth. So only the way of the tool in this pass clears the groove.
pub(super) fn contact(path: &Toolpath, p: &ThreadParams, x: &ThreadHole) -> Result<(f64, f64), GenError> {
    let r = 0.5 * p.tool_diameter;
    let (mut entry, mut cut, mut before) = (0.0_f64, 0.0_f64, 0.0_f64);
    let cuts = |m: &Move| m.arc.is_some() && depth_at(p, x, m.from).max(depth_at(p, x, m.to)) > ROUND;
    for run in path.moves.chunk_by(|a, b| cuts(a) && cuts(b)).filter(|run| run.iter().all(cuts)) {
        let deep = run.iter().map(|m| depth_at(p, x, m.to)).fold(0.0, f64::max);
        if deep <= before + ROUND {
            continue;
        }
        crate::cancel::check_inner()?;
        let mut way: Vec<Point2> = Vec::new();
        // The cut is the same all along the helix: three radii of it show it.
        let mut left = 3.0 * r;
        for m in run {
            let on_helix = round_the_axis(m, x);
            let turn = turn(m);
            let radius = m.arc.map_or(0.0, |a| (m.from.x - a.center.x).hypot(m.from.y - a.center.y));
            let length = radius * turn.abs();
            let n = (length / (WAY * r.min(radius))).ceil().max(1.0);
            for i in 0..=n as u32 {
                let q = place(m, turn, f64::from(i) / n);
                let q = Point2::new(q.x, q.y);
                if i % 4 == 0 {
                    let deg = touched(p, x, &way, q, before);
                    let worst = if on_helix { &mut cut } else { &mut entry };
                    *worst = worst.max(deg);
                }
                way.push(q);
                if on_helix {
                    left -= length / n;
                }
                if left <= 0.0 {
                    break;
                }
            }
            if left <= 0.0 {
                break;
            }
        }
        before = deep;
    }
    Ok((entry, cut))
}

/// The angle (degrees) of the rim of a tool at `q` that stands in the wall,
/// where the wall is cut to `before` and the tool came along `way`.
fn touched(p: &ThreadParams, x: &ThreadHole, way: &[Point2], q: Point2, before: f64) -> f64 {
    let r = 0.5 * p.tool_diameter;
    let solid = |e: &Point2| {
        let far = (e.x - x.xy.x).hypot(e.y - x.xy.y);
        let in_wall = if p.external { far < x.radius - before - SKIN } else { far > x.radius + before + SKIN };
        in_wall && !way.iter().rev().any(|w| (e.x - w.x).hypot(e.y - w.y) < r + 0.1 * SKIN)
    };
    let rim = |i: u32| {
        let a = TAU * f64::from(i) / f64::from(RIM);
        Point2::new(q.x + (r + SKIN) * a.cos(), q.y + (r + SKIN) * a.sin())
    };
    f64::from((0..RIM).filter(|i| solid(&rim(*i))).count() as u32) * 360.0 / f64::from(RIM)
}
