//! The ball, the shank, the holder and the spindle of a probe at the end of its search, and
//! whether a body is in the way of one of them (#8908). Each part is an upright cylinder
//! that goes up without an end from its lower end. Nothing is sampled: what stands over the
//! lower end of a part is laid down in the plan view, and its distance from the axis counts.
//!
//! Provenance: plain plane geometry, our own.

use std::collections::HashMap;

use crate::geometry::{Point3, Triangle};
use crate::tools::Tool;
use crate::verify::POSTED_ROUNDING;

/// A part reaches this much further than its radius.
const PAST: f64 = 1.01;
/// Two outlines that are this near are one line, mm.
const SAME: f64 = 1e-6;

/// A place in the plan view, from the axis of the probe.
type Flat = (f64, f64);

/// One part: how far it reaches, and its lower end at the end of the search.
struct Part {
    reach: f64,
    from: f64,
}

pub(super) struct Parts {
    at: Point3,
    parts: Vec<Part>,
    /// Over this height nothing may stand, wherever it is: from there a part has no
    /// stated width.
    pub limit: f64,
}

impl Parts {
    /// `touch`: the place, and the height over which nothing may be under the ball. `low`: the
    /// end of the search. `spindle`: its radius, and the height from which it is not stated.
    pub(super) fn of(tool: &Tool, (at, touch, low): (Point3, f64, f64), spindle: (Option<f64>, impl Fn(f64) -> Option<f64>)) -> Self {
        let g = tool.geom();
        let shank = low + g.flute_len;
        let holder = shank + g.shank_len;
        let nose = holder + g.holder_len;
        let mut parts = vec![Part { reach: g.radius * PAST, from: touch }];
        let mut limit = spindle.1(nose).unwrap_or(f64::INFINITY);
        for (radius, from, long) in [(g.shank_radius, shank, g.shank_len), (g.holder_radius, holder, g.holder_len), (spindle.0.unwrap_or(0.0), nose, 0.0)] {
            if radius > 0.0 {
                parts.push(Part { reach: radius * PAST, from: from - POSTED_ROUNDING });
            } else if long > 0.0 {
                // A length with no diameter: how wide it is, nobody knows.
                limit = limit.min(from);
            }
        }
        Self { at, parts, limit: limit - POSTED_ROUNDING }
    }

    /// Is one of these convex bodies, each the hull of its corners, in the way? `taken`: the
    /// outline over which nothing of it stands any more.
    pub(super) fn hit(&self, corners: &[Point3], taken: Option<&Outline>) -> bool {
        corners.iter().any(|p| p.z > self.limit)
            || self.parts.iter().any(|part| {
                let over = self.over(corners, part.from);
                let far = distance(&over);
                far <= part.reach && !taken.is_some_and(|t| t.covers(&over, part.reach, self.at))
            })
    }

    /// The plan view of what the hull of `corners` has over the height `from`.
    fn over(&self, corners: &[Point3], from: f64) -> Vec<Flat> {
        let flat = |p: Point3| (p.x - self.at.x, p.y - self.at.y);
        let mut all: Vec<Flat> = corners.iter().filter(|p| p.z > from).map(|p| flat(*p)).collect();
        if all.is_empty() || all.len() == corners.len() {
            return hull(all);
        }
        for high in corners.iter().filter(|p| p.z > from) {
            for low in corners.iter().filter(|p| p.z <= from) {
                let t = (high.z - from) / (high.z - low.z);
                let ((a, b), (c, d)) = (flat(*high), flat(*low));
                all.push((a + t * (c - a), b + t * (d - b)));
            }
        }
        hull(all)
    }
}

/// The outline in the plan view of an upright stock: what stood over it is taken away.
pub(super) struct Outline {
    mesh: Vec<Triangle>,
    /// The edges where the plan view can end: each edge that is not between two facets that
    /// both look up, or both look down. An inner step has such an edge too. It is no end, and
    /// it only makes this stricter.
    rim: Vec<(Point3, Point3)>,
}

impl Outline {
    pub(super) fn of(mesh: Vec<Triangle>) -> Self {
        type Key = [u64; 3];
        let key = |p: Point3| -> Key { [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits()) };
        let mut edges: HashMap<(Key, Key), (Point3, Point3, Vec<i8>)> = HashMap::new();
        for t in &mesh {
            let area = cross(flat_of(t.a), flat_of(t.b), flat_of(t.c));
            let way = if area.abs() <= SAME * SAME { 0 } else if area > 0.0 { 1 } else { -1 };
            for (a, b) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
                let (p, q) = (key(a), key(b));
                edges.entry(if p <= q { (p, q) } else { (q, p) }).or_insert_with(|| (a, b, Vec::new())).2.push(way);
            }
        }
        let inner = |ways: &[i8]| matches!(ways, [1, 1] | [-1, -1]);
        let rim = edges.into_values().filter(|(_, _, ways)| !inner(ways)).map(|(a, b, _)| (a, b)).collect();
        Self { mesh, rim }
    }

    /// Is all of `body` that is in the reach over this outline? It is, where one place of it
    /// is, and no end of the outline goes through it.
    fn covers(&self, body: &[Flat], reach: f64, at: Point3) -> bool {
        let flat = |p: Point3| (p.x - at.x, p.y - at.y);
        let Some(inside) = within(body, reach) else { return false };
        let over = |t: &Triangle| {
            let (a, b, c) = (flat(t.a), flat(t.b), flat(t.c));
            let sides = [cross(a, b, inside), cross(b, c, inside), cross(c, a, inside)];
            cross(a, b, c).abs() > SAME * SAME && (sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0))
        };
        self.mesh.iter().any(over) && !self.rim.iter().any(|(a, b)| clip(flat(*a), flat(*b), body).is_some_and(|(a, b)| to_line(a, b) <= reach))
    }
}

fn flat_of(p: Point3) -> Flat {
    (p.x, p.y)
}

/// Twice the area of `a`, `b`, `c`: positive when they turn to the left.
fn cross(a: Flat, b: Flat, c: Flat) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// The hull of these places, to the left. Of a body that stands on edge it is a line.
fn hull(mut all: Vec<Flat>) -> Vec<Flat> {
    all.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    all.dedup();
    if all.len() < 3 {
        return all;
    }
    let half = |places: &mut dyn Iterator<Item = Flat>| {
        let mut side: Vec<Flat> = Vec::new();
        for p in places {
            while let [.., a, b] = side[..] && cross(a, b, p) <= 0.0 {
                side.pop();
            }
            side.push(p);
        }
        side.pop();
        side
    };
    let mut round = half(&mut all.iter().copied());
    round.extend(half(&mut all.iter().rev().copied()));
    round
}

fn sides(of: &[Flat]) -> impl Iterator<Item = (Flat, Flat)> + '_ {
    of.iter().enumerate().map(|(k, a)| (*a, of[(k + 1) % of.len()]))
}

/// The place of the line from `a` to `b` that is next to the axis.
fn next_to_axis(a: Flat, b: Flat) -> Flat {
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    let long = x * x + y * y;
    let t = if long > 0.0 { (-(a.0 * x + a.1 * y) / long).clamp(0.0, 1.0) } else { 0.0 };
    (a.0 + t * x, a.1 + t * y)
}

fn to_line(a: Flat, b: Flat) -> f64 {
    let p = next_to_axis(a, b);
    p.0.hypot(p.1)
}

/// How far the hull is from the axis: 0 when the axis goes through it, and no end for none.
fn distance(of: &[Flat]) -> f64 {
    if of.len() > 2 && sides(of).all(|(a, b)| cross(a, b, (0.0, 0.0)) >= 0.0) {
        return 0.0;
    }
    sides(of).map(|(a, b)| to_line(a, b)).fold(f64::INFINITY, f64::min)
}

/// A place that is in the hull and in the reach, and on the edge of neither. `None` where
/// they only touch.
fn within(of: &[Flat], reach: f64) -> Option<Flat> {
    if of.len() < 3 {
        return None;
    }
    let n = of.len() as f64;
    let middle = of.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
    let near = if distance(of) == 0.0 {
        (0.0, 0.0)
    } else {
        sides(of).map(|(a, b)| next_to_axis(a, b)).min_by(|p, q| p.0.hypot(p.1).total_cmp(&q.0.hypot(q.1)))?
    };
    let (room, far) = (reach - near.0.hypot(near.1), (middle.0 - near.0).hypot(middle.1 - near.1));
    if room <= SAME {
        return None;
    }
    let t = if far > 0.0 { (0.5 * room / far).min(0.5) } else { 0.0 };
    Some((near.0 + t * (middle.0 - near.0), near.1 + t * (middle.1 - near.1)))
}

/// The piece of the line from `a` to `b` that is in the hull, and not along its edge.
fn clip(a: Flat, b: Flat, of: &[Flat]) -> Option<(Flat, Flat)> {
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (p, q) in sides(of) {
        let long = (q.0 - p.0).hypot(q.1 - p.1);
        let [at_a, at_b] = [a, b].map(|v| cross(p, q, v) / long - SAME);
        if at_a < 0.0 && at_b < 0.0 {
            return None;
        }
        let t = at_a / (at_a - at_b);
        if at_a < 0.0 {
            from = from.max(t);
        } else if at_b < 0.0 {
            to = to.min(t);
        }
    }
    let at = |t: f64| (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
    (from <= to).then(|| (at(from), at(to)))
}

#[cfg(test)]
#[path = "probe_way_parts_tests.rs"]
mod tests;
