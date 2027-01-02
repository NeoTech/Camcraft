//! #8658: the flat turn that an extra pass of a helix ends on, beside a
//! "Do not touch" item. Split from `contour_avoid_start` (the 400-line law).
//! Provenance: our own plunge law for the orbit of `entry::helix_about`; no
//! vendor material consulted.

use std::f64::consts::TAU;

use camcraft_sim::verify::Cutter;

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath, lattice};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::super::arcs::ARC_FIT_TOL;
use super::super::contour::ContourParams;
use super::super::contour_arc_lane::stock_ceiling;
use super::super::contour_avoid_stock::{Opened, stock_planes};
use super::super::contour_entry::say;

#[path = "contour_flat_turns.rs"]
pub mod flat_turns;
use flat_turns::Beside;

/// Where the helix of a pass lands on its plane `z`: the last helix arc onto
/// it among the moves from `n0` on. `None` where the pass flew no helix.
pub(super) fn landing(b: &PathBuilder, n0: usize, z: f64) -> Option<usize> {
    let new = b.moves().get(n0..)?;
    new.iter().rposition(|m| lands(m) && m.to.z == z).map(|k| n0 + k)
}

/// A helix arc that goes down.
fn lands(m: &Move) -> bool {
    m.kind == MoveKind::Feed && m.to.z < m.from.z && m.arc.is_some_and(|a| a.plane.is_xy())
}

/// Lay the flat turn in after the landing `k`: the orbit flown once more at
/// the plane, in the helix's own sense. `false`, and nothing changed, where
/// `k` is no landing or the builder refuses.
fn lay(b: &mut PathBuilder, k: usize) -> bool {
    let Some((d, feed, arc)) = b.moves().get(k).filter(|m| lands(m)).and_then(|m| Some((m.to, m.feed, m.arc?))) else {
        return false;
    };
    let far = Point3::new(lattice(2.0 * arc.center.x - d.x), lattice(2.0 * arc.center.y - d.y), d.z);
    b.splice_after(k, |b| {
        b.push_arc(MoveKind::Feed, far, feed, arc.center, arc.ccw);
        b.push_arc(MoveKind::Feed, d, feed, arc.center, arc.ccw);
    })
}

/// #8658: the helix of a pass lands on its plane with no flat turn, so the
/// floor under its orbit slopes up toward the plane above. The next level's
/// helix can start lower on that orbit (the fed stand-in of `start_plane`),
/// and then it cuts under the slope deeper than a stepdown. Thus the orbit
/// is flown once more, flat, right where the helix lands: the moves after
/// the landing follow as they were, so the tool never flies back to it.
///
/// This runs once, on the whole path, and `landings` are the places in it.
/// No plan of a level thus reads a turn: the path is main's path, and the
/// turns that are safe in it. A turn is left out, and main's helix stands,
/// - where a turn left out before leaves its own slope standing, so that
///   this one would cut deeper than a stepdown ([`one_step`]);
/// - where main's path does not fly the same orbit all round at the plane
///   or under it too, just after or later ([`flown_again`]). With it the tool
///   goes nowhere in the turn where it does not go on main's path. So a turn
///   alone can hit nothing: no item, clamp or part, seen by the planner or
///   not, at a copy of a pattern folder, or moved after the plan;
/// - where it crosses another feed by law (a) ([`crossed`]). Two flat feeds
///   at one Z can cross where the sloped helix only grazed the plane, and a
///   later level's extra passes come back to the planes of the ones before.
///
/// A turn that the builder refuses is said in `notes`, never dropped
/// silently.
pub(in crate::machining2d) fn fly_flat(b: &mut PathBuilder, landings: &[usize], p: &ContourParams, beside: Beside<'_>, notes: &mut Vec<String>) {
    if beside.no_turns() {
        return;
    }
    let (mut all, mut turns) = (b.clone(), Vec::new());
    for &k in landings.iter().rev() {
        if lay(&mut all, k) {
            turns.push(k);
        } else if let Some(m) = b.moves().get(k) {
            beside.turned();
            say(notes, format!("entry: the flat turn of the helix onto Z {:.3} at ({:.3}, {:.3}) could not go in where the helix lands - that level's floor under the orbit may slope", m.to.z, m.to.x, m.to.y));
        }
    }
    if turns.is_empty() {
        return;
    }
    turns.reverse();
    let all = all.moves();
    let pairs = crate::verify::crossed_pairs(&Toolpath::new(all.to_vec()), ARC_FIT_TOL);
    let mut owner = vec![None; all.len()];
    for (n, &k) in turns.iter().enumerate() {
        // Each turn before this one moved it two moves on.
        owner.iter_mut().skip(k + 1 + 2 * n).take(2).for_each(|o| *o = Some(n));
    }
    let (mut flown, mut opened) = (Vec::with_capacity(all.len()), Opened::default());
    let mut keep = vec![false; turns.len()];
    let mut moves = all.iter().zip(&owner);
    while let Some((&m, o)) = moves.next() {
        let Some(n) = *o else {
            flown.push(m);
            continue;
        };
        let arcs: Vec<Move> = std::iter::once(m).chain(moves.next().map(|(&m, _)| m)).collect();
        opened.read(&flown);
        if flown_again(b.moves(), &arcs, &beside.spec.cutter) && one_step(&opened, &arcs, p) && !crossed(n, &pairs, &owner, &keep) {
            flown.extend(arcs);
            keep[n] = true;
        }
    }
    for (&k, _) in turns.iter().zip(&keep).rev().filter(|&(_, &kept)| kept) {
        beside.turned();
        lay(b, k);
    }
}

/// Does the turn cut at most one stepdown into the stock that the path
/// before it left? A sloped cut is read at its higher end, so the slope of
/// a pass that kept no turn counts as standing.
fn one_step(opened: &Opened, arcs: &[Move], p: &ContourParams) -> bool {
    let orbit: Vec<Point2> = arcs.iter().flat_map(super::polyline).collect();
    let z = arcs.iter().fold(f64::INFINITY, |z, m| z.min(m.to.z));
    stock_planes(opened, stock_ceiling(p), p.stepdown, p.tool_diameter * 0.5, &[&orbit], z).len() <= 1
}

/// Does `path`, main's path, fly the orbit of the turn `arcs` all round over
/// the plane of the turn, and all round under it? On the plane counts as both.
/// The tool of the turn is then inside of what the tool on these flights goes
/// through: the lower one holds all that is as wide or wider farther up, and
/// between the two no band of the tool is too short ([`Cutter::least_run`]).
fn flown_again(path: &[Move], arcs: &[Move], cutter: &Cutter) -> bool {
    let Some((t, turn)) = arcs.first().and_then(|m| Some((m, m.arc?))) else { return false };
    let half = 0.5 * cutter.least_run();
    let round = |lo: f64, hi: f64| {
        let same = |m: &&Move| {
            let on = |p: Point3| ((p.x - turn.center.x).hypot(p.y - turn.center.y) - radius(t.from, turn.center)).abs() <= SAME;
            m.arc.is_some_and(|a| a.plane.is_xy() && (a.center.x - turn.center.x).hypot(a.center.y - turn.center.y) <= SAME)
                && on(m.from) && on(m.to) && [m.from.z, m.to.z].iter().all(|z| (lo..=hi).contains(z))
        };
        all_round(path.iter().filter(same), turn.center, SAME / radius(t.from, turn.center).max(SAME))
    };
    let z = t.from.z;
    round(z, z + half) && round(z - half, z)
}

/// Two places nearer than this (mm) are one: twice the lattice of a path.
const SAME: f64 = 2e-4;

fn radius(p: Point3, c: Point2) -> f64 {
    (p.x - c.x).hypot(p.y - c.y)
}

/// Do the XY arcs `moves` about `c` go through each angle, up to gaps of `eps`?
fn all_round<'a>(moves: impl Iterator<Item = &'a Move>, c: Point2, eps: f64) -> bool {
    let at = |p: Point3| (p.y - c.y).atan2(p.x - c.x).rem_euclid(TAU);
    let mut spans: Vec<[f64; 2]> = Vec::new();
    for m in moves {
        let (from, to) = if m.arc.is_some_and(|a| a.ccw) { (at(m.from), at(m.to)) } else { (at(m.to), at(m.from)) };
        let wide = (to - from).rem_euclid(TAU);
        let wide = if m.from.x == m.to.x && m.from.y == m.to.y { TAU } else { wide };
        spans.extend([[from, from + wide], [from - TAU, from - TAU + wide]]);
    }
    spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
    spans.iter().fold(0.0, |end: f64, s| if s[0] <= end + eps { end.max(s[1]) } else { end }) >= TAU - eps
}

/// Is turn `n` in a crossing pair with a move of main's path or with a turn
/// that stays? A pair with a later turn is judged when that one's place
/// comes. [`crate::verify::crossed_pairs`] is the exact law: the verifier
/// takes only touches at a joint out of it, so it reports no pair more.
fn crossed(n: usize, pairs: &[[usize; 2]], owner: &[Option<usize>], keep: &[bool]) -> bool {
    let of = |i: usize| owner.get(i).copied().flatten();
    let stays = |o: Option<usize>| o.is_none_or(|m| m == n || keep.get(m).is_some_and(|&k| k));
    pairs.iter().any(|&[i, j]| of(i) == Some(n) && stays(of(j)) || of(j) == Some(n) && stays(of(i)))
}

#[cfg(test)]
#[path = "contour_avoid_flat_turn_tests.rs"]
mod tests;
