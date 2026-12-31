//! The facets about one edge of a mesh of closed bodies (#9414, #9687).
//!
//! ## The laws here
//!
//! - **Not more than half of the facets on an edge are on one side of it**
//!   ([`crowded_edge`]). A closed body that has facets on an edge has an even
//!   number of them there, and no two at one place: two would be a body that has no
//!   thickness beside the edge. So each facet has a partner of its own body on a different side.
//!   At the rim of an open sheet with two sides, against a closed block, three of
//!   four facets go down: the two sides of the sheet and the wall of the block. The
//!   facets on the edge show it, so no body over, below or about the gap hides it.
//! - **Facets that no edge links are of different bodies** ([`linked`]). So each
//!   linked group of closed bodies is closed alone, and a cover that only stands over
//!   the gap is not read with the sheet.
//!
//! Both laws read whole facets: a mesh that is the sum of closed bodies has each
//! facet of each body. The mesh is healed first, so each edge has one key.
//!
//! Provenance: the boundary of a closed surface is zero, counted at each edge;
//! textbook topology (Botsch et al., "Polygon Mesh Processing", A K Peters 2010,
//! ch. 1). Our own code, no vendor material.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::{Point3, Triangle};

/// The bits of a corner. A healed mesh has the corners of one place on one point.
pub type Key = [u64; 3];

/// The two ends of an edge, the lower key first.
pub type Edge = (Key, Key);

/// Two facets on an edge with an angle below this between them are on the same
/// side of it (a sine, 0.06 degrees).
const SAME_SIDE: f64 = 1e-3;

/// The part of the tolerance that two facets at one place can be apart: only rounding.
/// The weld has put the corners of the sheet and of the wall beside it on the same points,
/// and a sharp taper is often less than the whole tolerance thick where a low facet ends.
const ROUNDING: f64 = 0.1;

/// An edge with more facets is not judged: each of them is read with each other one.
const MOST_ON_EDGE: usize = 64;

/// A zero has one key: -0.0 and 0.0 are one place.
#[must_use]
pub fn key(p: Point3) -> Key {
    [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits())
}

/// The three corners of `t`, the same for each facet with these corners.
#[must_use]
pub fn corners(t: &Triangle) -> [Key; 3] {
    let mut corners = [t.a, t.b, t.c].map(key);
    corners.sort_unstable();
    corners
}

/// The three edges of `t`, each with its side ([`side_of`]). The side is read from the
/// lower end, so it is the same for each order of the corners.
pub fn edges_of(t: &Triangle) -> impl Iterator<Item = (Edge, Option<Point3>)> {
    [(t.a, t.b, t.c), (t.b, t.c, t.a), (t.c, t.a, t.b)].into_iter().map(|(p, q, far)| {
        let (k, l) = (key(p), key(q));
        if k <= l { ((k, l), side_of(p, q, far)) } else { ((l, k), side_of(q, p, far)) }
    })
}

/// The way from the edge `p`..`q` to the corner `far` of its facet, square to the
/// edge. Its length is the height of the facet. `None` for a facet with no area.
fn side_of(p: Point3, q: Point3, far: Point3) -> Option<Point3> {
    let (along, to) = (q - p, far - p);
    let t = to.dot(along) / along.dot(along);
    let side = to - Point3::new(along.x * t, along.y * t, along.z * t);
    let len2 = side.dot(side);
    (len2.is_finite() && len2 > 0.0).then_some(side)
}

/// A facet with a height up to `tol` on its longest side. It lies in the plane
/// of a neighbour and its side is only rounding, so it shows no fold.
#[must_use]
pub fn is_needle(t: &Triangle, tol: f64) -> bool {
    let len2 = |v: Point3| v.dot(v);
    let area = (t.b - t.a).cross(t.c - t.a);
    let longest = len2(t.b - t.a).max(len2(t.c - t.b)).max(len2(t.a - t.c));
    len2(area) <= tol * tol * longest
}

/// Are the sides `a` and `b` of one edge the same?
#[must_use]
pub fn same_side(a: Point3, b: Point3) -> bool {
    let off = a.cross(b);
    a.dot(b) > 0.0 && off.dot(off) < SAME_SIDE * SAME_SIDE * (a.dot(a) * b.dot(b))
}

/// Are the facets on the sides `a` and `b` also less than the rounding (`ROUNDING`)
/// apart, where the lower one ends? The two walls of a sharp wedge are on one side, but
/// its solid is between them.
fn at_one_place(a: Point3, b: Point3, tol: f64) -> bool {
    let (off, apart) = (a.cross(b), ROUNDING * tol);
    same_side(a, b) && off.dot(off) <= apart * apart * a.dot(a).max(b.dot(b))
}

/// The middle of the edge `e`.
#[must_use]
pub fn middle((p, q): &Edge) -> Point3 {
    let half = |i: usize| (f64::from_bits(p[i]) + f64::from_bits(q[i])) * 0.5;
    Point3::new(half(0), half(1), half(2))
}

/// The edges of `busy` that have more than half of their facets on one side, at one place
/// (`at_one_place`). A needle (up to `tol`) can be on each side, so it counts as a
/// partner only.
#[must_use]
pub fn crowded_edges(facets: &[Triangle], busy: &HashSet<Edge>, tol: f64) -> Vec<Edge> {
    let mut sides: HashMap<Edge, Vec<Option<Point3>>> = HashMap::new();
    for t in facets {
        let mut needle = None;
        for (edge, side) in edges_of(t).filter(|(edge, _)| busy.contains(edge)) {
            let side = side.filter(|_| !*needle.get_or_insert_with(|| is_needle(t, tol)));
            sides.entry(edge).or_default().push(side);
        }
    }
    sides.into_iter().filter(|(_, on)| is_crowded(on, tol)).map(|(edge, _)| edge).collect()
}

/// Are more than half of the facets on one edge at one place, each with each other? One
/// facet can be at one place with two that are not at one place with each other, as at the
/// edge of two sharp tapers. That is a doubt, and it says nothing. A body has no two of its
/// facets in such a set if it is thicker than the rounding where the lower one ends, so
/// closed bodies give it only with a thinner one. The order of the facets changes nothing.
fn is_crowded(on: &[Option<Point3>], tol: f64) -> bool {
    let sides: Vec<Point3> = on.iter().flatten().copied().collect();
    on.len() <= MOST_ON_EDGE
        && sides.iter().any(|a| {
            let with: Vec<Point3> = sides.iter().filter(|b| at_one_place(*a, **b, tol)).copied().collect();
            let each = |(i, b): (usize, &Point3)| with.iter().skip(i + 1).all(|c| at_one_place(*b, *c, tol));
            2 * with.len() > on.len() && with.iter().enumerate().all(each)
        })
}

/// `facets` in parts, each facet in one part: a part for each group with an edge of
/// `busy` that edges link, and then all other facets as one part. The groups and their
/// facets have the order of `facets`.
#[must_use]
pub fn linked(facets: &[Triangle], busy: &HashSet<Edge>) -> Vec<Vec<Triangle>> {
    let mut parent: Vec<usize> = (0..facets.len()).collect();
    let mut first: HashMap<Edge, usize> = HashMap::new();
    for (i, t) in facets.iter().enumerate() {
        for (edge, _) in edges_of(t) {
            let at = *first.entry(edge).or_insert(i);
            let (a, b) = (root(&mut parent, i), root(&mut parent, at));
            if let Some(slot) = parent.get_mut(a.max(b)) {
                *slot = a.min(b);
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<Triangle>> =
        busy.iter().filter_map(|edge| first.get(edge)).map(|i| (root(&mut parent, *i), Vec::new())).collect();
    let mut others = Vec::new();
    for (i, t) in facets.iter().enumerate() {
        groups.get_mut(&root(&mut parent, i)).unwrap_or(&mut others).push(*t);
    }
    groups.into_values().chain([others]).filter(|part| !part.is_empty()).collect()
}

/// The lowest facet of the group of `i`, with the way to it made shorter.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while let Some(p) = parent.get(i).copied().filter(|p| *p != i) {
        let up = parent.get(p).copied().unwrap_or(p);
        if let Some(slot) = parent.get_mut(i) {
            *slot = up;
        }
        i = up;
    }
    i
}

#[cfg(test)]
#[path = "edge_sides_tests.rs"]
mod tests;
