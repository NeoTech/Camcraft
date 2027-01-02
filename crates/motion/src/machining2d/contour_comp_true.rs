//! True tangent joins for the text of a wear-compensated span (#9911).
//!
//! Under wear the control offsets the posted centre walk by its register,
//! and offsets it again on every join. A walk fitted at the operation's
//! tolerance joins a line to its corner arc, or two halves of one bore,
//! up to that tolerance off true tangent: nothing at a zero register, but
//! a non-zero one leaves two offset blocks that miss each other by a hair
//! on the inside of the turn, which a control reads as a gouge. This pass
//! puts each such join on the tangent point it stands for: halves of one
//! circle share its centre, a corner arc touches both its walls, a lead
//! arc touches the wall and the straight before it. A join that is a real
//! corner, or that would move further than the fit's own error, stays.
//! Sliver blocks go first (`contour_comp_clean`).
//!
//! Provenance: plane tangency (line and circle); our own bounds.

use crate::cl::{ArcMove, Move};
use crate::geo2d::Point2;

/// Turns under this (rad) are a fit's, not the drawing's, when moving the
/// join to the tangent point stays within the fit's error.
const NEAR: f64 = 0.2;

pub(super) type V = Point2;

pub(super) fn add(a: V, b: V, k: f64) -> V {
    Point2::new(a.x + b.x * k, a.y + b.y * k)
}
pub(super) fn sub(a: V, b: V) -> V {
    Point2::new(a.x - b.x, a.y - b.y)
}
pub(super) fn dot(a: V, b: V) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(super) fn cross(a: V, b: V) -> f64 {
    a.x * b.y - a.y * b.x
}
pub(super) fn left(a: V) -> V {
    Point2::new(-a.y, a.x)
}
pub(super) fn len(a: V) -> f64 {
    a.x.hypot(a.y)
}
pub(super) fn unit(a: V) -> Option<V> {
    let l = len(a);
    (l > 1e-9).then(|| Point2::new(a.x / l, a.y / l))
}

/// One block: its circle when it is an arc.
#[derive(Clone, Copy)]
struct Block {
    from: V,
    to: V,
    /// Centre, radius, counter-clockwise.
    arc: Option<(V, f64, bool)>,
    /// Which run of one circle it belongs to.
    run: usize,
}

impl Block {
    fn tangent(&self, at: V) -> Option<V> {
        match self.arc {
            None => unit(sub(self.to, self.from)),
            Some((c, _, ccw)) => unit(sub(at, c)).map(|u| if ccw { left(u) } else { left(Point2::new(-u.x, -u.y)) }),
        }
    }

    fn sweep(&self) -> f64 {
        self.arc.map_or(0.0, |(c, _, ccw)| super::lead_ext::arc_sweep(self.from, c, ccw, self.to).abs())
    }

    fn middle(&self) -> V {
        let Some((c, r, ccw)) = self.arc else { return self.from };
        let u = sub(self.from, c);
        let a = u.y.atan2(u.x) + self.sweep() * if ccw { 0.5 } else { -0.5 };
        Point2::new(c.x + r * a.cos(), c.y + r * a.sin())
    }
}

/// Do `a` and the block after it run on without a corner?
fn smooth(a: &Block, b: &Block) -> bool {
    match (a.tangent(a.to), b.tangent(b.from)) {
        (Some(t), Some(u)) => cross(t, u).atan2(dot(t, u)).abs() < NEAR,
        _ => false,
    }
}

/// Give the halves of one circle that circle: the longest of them speaks.
fn join_runs(v: &mut [Block], tol: f64) {
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        if v[i].arc.is_some() {
            while j + 1 < v.len() && smooth(&v[j], &v[j + 1]) && v[j].arc.map(|a| a.2) == v[j + 1].arc.map(|a| a.2) {
                let run = &v[i..=j + 1];
                let host = run.iter().max_by(|a, b| a.sweep().total_cmp(&b.sweep())).and_then(|b| b.arc);
                let Some((c, r, _)) = host else { break };
                if !run.iter().all(|b| [b.from, b.to, b.middle()].iter().all(|q| (len(sub(*q, c)) - r).abs() <= tol)) {
                    break;
                }
                j += 1;
            }
            let host = v[i..=j].iter().max_by(|a, b| a.sweep().total_cmp(&b.sweep())).and_then(|b| b.arc);
            for b in &mut v[i..=j] {
                b.arc = host;
            }
        }
        for b in &mut v[i..=j] {
            b.run = i;
        }
        i = j + 1;
    }
}

/// The circle of a corner arc set against the wall lines it runs on from
/// and into (a point on each and its travel): touching both, or the one.
fn seat(arc: (V, f64, bool), before: Option<(V, V)>, after: Option<(V, V)>, tol: f64) -> (V, f64, bool) {
    let (c, r, ccw) = arc;
    let s = if ccw { 1.0 } else { -1.0 };
    let off = |(p, d): (V, V), r: f64| s * r - dot(left(d), sub(c, p));
    let (q, rr) = match (before, after) {
        (Some(a), Some(b)) => {
            let den = cross(a.1, b.1);
            if den.abs() > 0.05 {
                let (oa, ob) = (off(a, r), off(b, r));
                (add(add(c, b.1, oa / den), a.1, -ob / den), r)
            } else {
                let rr = 0.5 * dot(left(a.1), sub(b.0, a.0)) * s;
                (add(c, left(a.1), off(a, rr)), rr)
            }
        }
        (Some(l), None) | (None, Some(l)) => (add(c, left(l.1), off(l, r)), r),
        (None, None) => (c, r),
    };
    if len(sub(q, c)) <= tol && (rr - r).abs() <= tol { (q, rr, ccw) } else { arc }
}

/// Where a tangent from `p` touches the circle, the touch nearest `near`.
fn touch(p: V, (c, r, _): (V, f64, bool), near: V) -> Option<V> {
    let d = sub(p, c);
    let l2 = dot(d, d);
    if l2 <= r * r {
        return None;
    }
    let (a, h) = (r * r / l2, r * (l2 - r * r).sqrt() / l2);
    let m = Point2::new(c.x + d.x * a, c.y + d.y * a);
    let (q, w) = (add(m, left(d), h), add(m, left(d), -h));
    Some(if len(sub(q, near)) < len(sub(w, near)) { q } else { w })
}

/// The lead arc set on the wall block it meets at `s`: its circle.
fn lead_circle(lead: (V, f64, bool), wall: &Block, s: V) -> Option<(V, f64, bool)> {
    let (_, r, ccw) = lead;
    let c = match wall.arc {
        None => add(s, left(wall.tangent(s)?), if ccw { r } else { -r }),
        Some((w, big, wall_ccw)) => add(w, unit(sub(s, w))?, if wall_ccw == ccw { big - r } else { big + r }),
    };
    Some((c, r, ccw))
}

/// `moves` - straight, lead arc, wall, lead arc, straight, on one plane -
/// with slivers removed and each near-tangent join on its tangent point.
/// `tol` is the fit's tolerance; `arcs` says which ends carry a lead arc.
/// The span's two ends never move. Anything unproved returns the walk as
/// it came.
pub(super) fn true_up(moves: &[Move], tol: f64, arcs: (bool, bool)) -> Vec<Move> {
    let near = 1.5 * tol + 1e-4;
    let min_moves = 3 + usize::from(arcs.0) + usize::from(arcs.1);
    let (w0, w1) = (if arcs.0 { 2 } else { 1 }, moves.len().saturating_sub(if arcs.1 { 2 } else { 1 }));
    if moves.len() < min_moves || w0 >= w1 {
        return moves.to_vec();
    }
    let clean = |m: &[Move]| {
        if m.len() < min_moves {
            return m.to_vec();
        }
        // Pin the two flanking lead blocks (lead arc when present, otherwise
        // the straight G41/G40 block itself) so wall slivers beside either a
        // lead arc or a mixed Perpendicular lead are candidates (#9911).
        let s0 = usize::from(arcs.0);
        let s1 = m.len() - usize::from(arcs.1);
        [&m[..s0], &super::contour_comp_clean::without_slivers_min(&m[s0..s1], near, 3), &m[s1..]].concat()
    };
    // Setting a join on its tangent point can shorten the block beside it to
    // a sliver, so the pair runs twice.
    let once = on_tangents(&clean(moves), near, arcs);
    on_tangents(&clean(&once), near, arcs)
}

fn on_tangents(moves: &[Move], near: f64, arcs: (bool, bool)) -> Vec<Move> {
    let n = moves.len();
    if n < 3 + usize::from(arcs.0) + usize::from(arcs.1) {
        return moves.to_vec();
    }
    let xy = |q: crate::geometry::Point3| Point2::new(q.x, q.y);
    let mut v: Vec<Block> = moves
        .iter()
        .enumerate()
        .map(|(run, m)| Block {
            from: xy(m.from),
            to: xy(m.to),
            arc: m.arc.map(|a| (a.center, len(sub(xy(m.from), a.center)), a.ccw)),
            run,
        })
        .collect();
    let (w0, w1) = (if arcs.0 { 2 } else { 1 }, if arcs.1 { n - 2 } else { n - 1 });
    if w0 >= w1 {
        return moves.to_vec();
    }
    join_runs(&mut v[w0..w1], near);
    let was = v.clone();
    let wall_line = |k: usize| was[k].arc.is_none().then(|| was[k].tangent(was[k].from).map(|d| (was[k].from, d))).flatten();
    for i in w0..w1 {
        let head = i == w0 || was[i].run != was[i - 1].run;
        if !head || was[i].arc.is_none() {
            continue;
        }
        let j = (i..w1).take_while(|&k| was[k].arc.is_some() && was[k].run == was[i].run).last().unwrap_or(i);
        let before = (i > w0 && smooth(&was[i - 1], &was[i])).then(|| wall_line(i - 1)).flatten();
        let after = (j + 1 < w1 && smooth(&was[j], &was[j + 1])).then(|| wall_line(j + 1)).flatten();
        if let Some(a) = was[i].arc {
            let a = seat(a, before, after, near);
            for b in &mut v[i..=j] {
                b.arc = Some(a);
            }
        }
    }
    let mut at: Vec<V> = moves.iter().map(|m| xy(m.from)).chain(std::iter::once(xy(moves[n - 1].to))).collect();
    let on = |q: V, (c, r, _): (V, f64, bool)| unit(sub(q, c)).map_or(q, |u| add(c, u, r));
    let foot = |(c, r, _): (V, f64, bool), k: usize| {
        wall_line(k)
            .filter(|&(p, d)| (dot(left(d), sub(c, p)).abs() - r).abs() < 1e-6)
            .map(|(p, d)| add(p, d, dot(sub(c, p), d)))
    };
    for k in w0..=w1 {
        let (a, b) = ((k > w0).then(|| &v[k - 1]), (k < w1).then(|| &v[k]));
        let q = match (a.and_then(|b| b.arc), b.and_then(|b| b.arc)) {
            (Some(x), Some(_)) if v[k - 1].arc == v[k].arc => Some(on(at[k], x)),
            (Some(x), None) if b.is_some() && smooth(&was[k - 1], &was[k]) => foot(x, k),
            (None, Some(x)) if a.is_some() && smooth(&was[k - 1], &was[k]) => foot(x, k - 1),
            (Some(x), None) if b.is_none() => Some(on(at[k], x)),
            (None, Some(x)) if a.is_none() => Some(on(at[k], x)),
            _ => None,
        };
        at[k] = q.unwrap_or(at[k]);
    }
    for (has, arc, wall, joint, end, outer) in [(arcs.0, 1, w0, w0, 0, 1), (arcs.1, n - 2, w1 - 1, w1, n, n - 1)] {
        if !has {
            continue;
        }
        let (Some(lead), true) = (v[arc].arc, smooth(&was[arc.min(wall)], &was[arc.max(wall)])) else { continue };
        let wall = Block { from: at[wall], to: at[wall + 1], ..v[wall] };
        if let Some(c) = lead_circle(lead, &wall, at[joint])
            && let Some(q) = touch(at[end], c, at[outer])
        {
            v[arc].arc = Some(c);
            at[outer] = q;
        }
    }
    // Every join stays within the fit's error: sag `tol` moves a tangent
    // point by up to sqrt(2 r tol).
    for k in 0..=n {
        let r = [k.checked_sub(1), (k < n).then_some(k)].into_iter().flatten().filter_map(|i| v[i].arc.map(|a| a.1)).fold(0.0, f64::max);
        let from = if k < n { xy(moves[k].from) } else { xy(moves[n - 1].to) };
        if !at[k].x.is_finite() || !at[k].y.is_finite() || len(sub(at[k], from)) > 3.0 * (2.0 * r * near).sqrt() + near {
            return moves.to_vec();
        }
    }
    let mut out: Vec<Move> = Vec::with_capacity(n);
    for (k, m) in moves.iter().enumerate() {
        let mut m = *m;
        if k > 0 {
            (m.from.x, m.from.y) = (at[k].x, at[k].y);
        }
        if k + 1 < n {
            (m.to.x, m.to.y) = (at[k + 1].x, at[k + 1].y);
        }
        m.arc = m.arc.zip(v[k].arc).map(|(a, (center, _, _))| ArcMove { center, ..a });
        let (a, b) = (sub(xy(m.to), xy(m.from)), sub(xy(moves[k].to), xy(moves[k].from)));
        if len(a) < 1e-6 && len(b) >= 1e-6 || m.arc.is_none() && dot(a, b) <= 0.0 {
            return moves.to_vec();
        }
        if let Some(arc_new) = m.arc {
            let (r0, r1) = (len(sub(xy(m.from), arc_new.center)), len(sub(xy(m.to), arc_new.center)));
            let was_err = moves[k].arc.map_or(0.0, |oa| {
                (len(sub(xy(moves[k].from), oa.center)) - len(sub(xy(moves[k].to), oa.center))).abs()
            });
            if !r0.is_finite() || !r1.is_finite() || r0 <= 1e-6 || r1 <= 1e-6 || (r0 - r1).abs() > was_err.max(1e-4) {
                return moves.to_vec();
            }
        }
        out.push(m);
    }
    out
}

#[cfg(test)]
#[path = "contour_comp_true_tests.rs"]
mod tests;
