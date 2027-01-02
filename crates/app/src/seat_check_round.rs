//! A lying round model on a top (#9505): where the whole stock is a regular prism that
//! lies level, its lowest side is that of a round (#8587), and no small grip where the
//! whole of it is on the foot. The proof is strict, and a model that it misses keeps its word.
//! Provenance: our own design; the circle is the least squares fit of [`super::scan`].

use super::{ENOUGH, scan};
use crate::geometry::{Point3, Triangle};
use crate::held_stock::{Foot, Held, Plan, Range};

/// So near is a corner to the circle, and to the plane of an end, mm.
const ON: f64 = 0.001;
/// So near are two directions the same one, as the sine between them.
const SAME_WAY: f64 = 1e-3;
/// So near over the lowest corner is a corner of the lowest side too, mm.
const LOWEST: f64 = 0.01;
/// The fewest sides of a prism that is a round, and the least diameter, mm.
const LEAST: (usize, f64) = (12, 2.0);

/// Is the stock a regular prism that lies level, with its lowest side at the height `z`
/// of a top, and that side and the line under the axis on the foot `foot`, over more than
/// 1.0 mm?
pub(super) fn lies_along(held: &Held, plan: &Plan, z: f64, foot: Foot) -> bool {
    if held.cut() {
        return false;
    }
    let Some(edges) = held.surface_facets().and_then(lowest_edges) else { return false };
    let low = edges.iter().fold(f64::INFINITY, |low, e| low.min(e[0].z));
    // A flat side over the edge of the foot in part is a grip that can be small.
    let on = |e: &[Point3; 2]| {
        let [a, b] = e.map(|p| plan.local(p.x, p.y));
        on_the_foot(a, b, foot) > ENOUGH
    };
    // The dearest question last.
    (low - z).abs() <= held.tol && edges.iter().all(on) && held.surface_is_one_body()
}

/// How long the part of the line from `a` to `b` is that lies on `foot`.
fn on_the_foot(a: Range, b: Range, foot: Foot) -> f64 {
    let mut part = (0.0_f64, 1.0_f64);
    for (from, to, r) in [(a.0, b.0, foot.0), (a.1, b.1, foot.1)] {
        let d = to - from;
        if d.abs() < 1e-12 {
            if from < r.0 || from > r.1 {
                return 0.0;
            }
            continue;
        }
        let (s, t) = ((r.0 - from) / d, (r.1 - from) / d);
        part = (part.0.max(s.min(t)), part.1.min(s.max(t)));
    }
    (part.1 - part.0).max(0.0) * (b.0 - a.0).hypot(b.1 - a.1)
}

/// The lowest edges along the axis of the regular prism that `facets` are (one where a
/// corner is down, two where a side is), and the line under the axis at their height;
/// `None` when they are none that lies level.
fn lowest_edges(facets: &[Triangle]) -> Option<Vec<[Point3; 2]>> {
    // A prism that lies level has facets that stand upright in two directions at most:
    // its ends, and the sides at a right angle to them.
    let mut ways: Vec<Range> = Vec::new();
    for t in facets {
        let (u, v) = ((t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z), (t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z));
        let n = (u.1 * v.2 - u.2 * v.1, u.2 * v.0 - u.0 * v.2, u.0 * v.1 - u.1 * v.0);
        let long = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt();
        if !long.is_finite() || long <= 1e-12 {
            return None;
        }
        let flat = n.0.hypot(n.1);
        if (n.2 / long).abs() >= 1e-4 || flat <= 0.0 {
            continue;
        }
        let way = (n.0 / flat, n.1 / flat);
        if !ways.iter().any(|w| (w.0 * way.1 - w.1 * way.0).abs() < SAME_WAY) {
            if ways.len() == 2 {
                return None;
            }
            ways.push(way);
        }
    }
    ways.into_iter().find_map(|axis| prism(facets, axis))
}

/// [`lowest_edges`] for the axis that runs `(x, y)`.
fn prism(facets: &[Triangle], (x, y): Range) -> Option<Vec<[Point3; 2]>> {
    // Along the axis, and (across it, up).
    let along = |p: Point3| p.x * x + p.y * y;
    let section = |p: Point3| (p.y * x - p.x * y, p.z);
    let corners = || facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let (from, to) = corners().map(along).fold((f64::INFINITY, f64::NEG_INFINITY), |o, s| (o.0.min(s), o.1.max(s)));
    let end = |p: Point3| {
        let s = along(p);
        if (s - from).abs() <= ON { Some(false) } else { ((s - to).abs() <= ON).then_some(true) }
    };
    if to - from <= 2.0 * ON || corners().any(|p| end(p).is_none()) {
        return None;
    }
    // A side goes from one end to the other; an end face is all at one.
    let is_side = |t: &Triangle| end(t.a) != end(t.b) || end(t.a) != end(t.c);
    let sides: Vec<Range> = facets.iter().filter(|t| is_side(t)).flat_map(|t| [t.a, t.b, t.c]).map(section).collect();
    let (u, w, r) = scan::circle(&sides)?;
    let off = |p: Range| (p.0 - u).hypot(p.1 - w) - r;
    if 2.0 * r < LEAST.1 - 2.0 * ON || sides.iter().any(|&p| off(p).abs() > ON) {
        return None;
    }
    // The corners of the ring in their order round the middle, each one time.
    let angle = |p: Range| (p.1 - w).atan2(p.0 - u);
    let apart = |a: Range, b: Range| (a.0 - b.0).hypot(a.1 - b.1);
    let mut ring = sides;
    ring.sort_by(|a, b| angle(*a).total_cmp(&angle(*b)));
    ring.dedup_by(|a, b| apart(*a, *b) <= ON);
    if ring.len() > 1 && apart(ring[0], ring[ring.len() - 1]) <= ON {
        ring.pop();
    }
    let n = ring.len();
    if n < LEAST.0 {
        return None;
    }
    // Equal sides all the way round: no sector is missing.
    let chords = (0..n).map(|k| apart(ring[k], ring[(k + 1) % n]));
    let (least, most) = chords.fold((f64::INFINITY, 0.0_f64), |o, c| (o.0.min(c), o.1.max(c)));
    if most - least > 2.0 * ON {
        return None;
    }
    // The corner of the ring at a corner of a facet.
    let slot = |p: Range| {
        let at = ring.partition_point(|c| angle(*c) < angle(p));
        [(at + n - 1) % n, at % n].into_iter().find(|&k| apart(ring[k], p) <= 2.0 * ON)
    };
    for t in facets {
        let all = [t.a, t.b, t.c].map(section);
        if !is_side(t) {
            // An end face: nothing of it stands out of the round.
            if all.into_iter().any(|p| off(p) > ON) {
                return None;
            }
            continue;
        }
        // A side lies between two corners that are next to each other.
        let mut slots = [slot(all[0])?, slot(all[1])?, slot(all[2])?];
        slots.sort_unstable();
        let [a, b, c] = slots;
        let two = if a == b { (a, c) } else { (a, b) };
        if (b != a && b != c) || !(two.1 == two.0 + 1 || (two.0 == 0 && two.1 == n - 1)) {
            return None;
        }
    }
    let low = ring.iter().fold(f64::INFINITY, |low, p| low.min(p.1));
    let edge = |&(across, up): &Range| [from, to].map(|s| Point3::new(s * x - across * y, s * y + across * x, up));
    // A flat that is rolled a little has its upper edge over `LOWEST`, and the axis says
    // on which side of its lower edge the bar lies.
    Some(ring.iter().filter(|p| p.1 <= low + LOWEST).chain([&(u, low)]).map(edge).collect())
}
