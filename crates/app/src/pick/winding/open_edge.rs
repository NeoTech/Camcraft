//! Is a mesh closed as a whole, and where is it not? (#9328) The winding check
//! asks it of each body, and it calls an edge with more than two facets a
//! fault. Here bodies can touch, share a face or overlap: each of them is
//! closed, so the sum of them is closed too.
//!
//! The mesh is closed when each edge has an even number of facets, and no edge
//! is a fold. Each line through such a mesh goes in and out the same number of
//! times, so no column of the simulation can miss a facet:
//!
//! - **The direction of a facet is not read.** The simulation does not read it,
//!   so a facet that faces the wrong way takes no material away.
//! - **Equal facets are counted in one of two ways for the whole mesh**: each of
//!   them (two bodies can have the same bottom), or one time (a facet that is
//!   there two times is no gap). Each way alone shows a closed surface.
//! - **A fold is an edge with all its facets on the same side.** A sheet with
//!   two sides has two facets on its free edge, but it has no solid behind it.
//!   The two sides can have different diagonals. A needle (a facet with a height
//!   up to the tolerance) shows no fold.
//!
//! - **No edge has more than half of its facets on one side** (#9687, `edge_sides`).
//!   Where closed bodies stand against the gap of a sheet with two sides, no
//!   edge is a fold, but the rim of the gap has too many facets on one side. The
//!   edge alone shows it, so a cover over the whole gap does not hide it.
//! - **A facet with the outside on its two sides is a sheet** (#9414, `sheet`),
//!   and so is a place with more facets than closed bodies can have (#9433).
//!   This finds a sheet when other bodies also have an edge on the rim. Only an
//!   edge with more than two facets can hide a gap, so other meshes are not asked.
//!
//! Gaps and T-vertices up to the tolerance are closed first ([`healed`]).
//!
//! Provenance: the boundary of a closed surface is zero, counted by parity;
//! textbook topology (Botsch et al., "Polygon Mesh Processing", A K
//! Peters 2010, ch. 1). Our own code, no vendor material.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use super::{CACHE_CAP, content_key, healed, sheet};
use crate::geometry::edge_sides::{Edge, corners, crowded_edges, edges_of, is_needle, linked, middle, same_side};
use crate::geometry::{Point3, Triangle};

thread_local! {
    static CACHE: RefCell<Vec<(u64, u64, Option<Point3>)>> = const { RefCell::new(Vec::new()) };
}

/// The middle of an edge where the mesh `tris` is not closed, with gaps up to
/// `tol` closed; `None` for a closed mesh. The edge with the lowest place is
/// given, so the answer does not change from run to run. Memoized by content.
#[must_use]
pub fn open_at(tris: &[Triangle], tol: f64) -> Option<Point3> {
    let key = (content_key(tris), tol.to_bits());
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(i) = cache.iter().position(|(k, t, _)| (*k, *t) == key) {
            let entry = cache.remove(i);
            cache.push(entry);
            return entry.2;
        }
        let at = read(tris, tol);
        if cache.len() >= CACHE_CAP {
            cache.remove(0);
        }
        cache.push((key.0, key.1, at));
        at
    })
}

/// The uses of an edge: the count of its facets, if that count is odd with each facet
/// counted and with equal facets counted one time, the side of one facet on it,
/// and whether a facet is on a different side.
struct Uses {
    facets: usize,
    all_odd: bool,
    once_odd: bool,
    side: Option<Point3>,
    solid: bool,
}

fn read(tris: &[Triangle], tol: f64) -> Option<Point3> {
    // The weld leaves such a facet out, and nothing says what it closed.
    if let Some(bad) = tris.iter().find(|t| ![t.a, t.b, t.c].iter().all(|p| p.is_finite())) {
        return Some(bad.a);
    }
    let mut facets = healed(tris, tol).facets;
    if facets.is_empty() {
        return Some(tris.first().map_or(Point3::ZERO, |t| t.a));
    }
    let mut seen = HashSet::new();
    let mut edges: HashMap<Edge, Uses> = HashMap::new();
    for t in &facets {
        let new = seen.insert(corners(t));
        let needle = is_needle(t, tol);
        for (edge, side) in edges_of(t) {
            let e = edges.entry(edge).or_insert(Uses { facets: 0, all_odd: false, once_odd: false, side, solid: false });
            e.facets += 1;
            e.all_odd = !e.all_odd;
            e.once_odd ^= new;
            e.solid |= needle || e.side.zip(side).is_some_and(|(a, b)| !same_side(a, b));
            e.side = e.side.or(side);
        }
    }
    let each_counts = edges.values().all(|e| !e.all_odd);
    let order = |a: &Point3, b: &Point3| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z));
    let gap = edges.iter().filter(|(_, e)| !e.solid || (!each_counts && e.once_odd)).map(|(k, _)| middle(k)).min_by(order);
    let busy: HashSet<Edge> = edges.iter().filter(|(_, e)| e.facets > 2).map(|(k, _)| *k).collect();
    if gap.is_some() || busy.is_empty() {
        return gap;
    }
    drop(edges);
    if !each_counts {
        // The mesh is closed with equal facets counted one time: read it so.
        seen.clear();
        facets.retain(|t| seen.insert(corners(t)));
    }
    if let Some(rim) = crowded_edges(&facets, &busy, tol).iter().map(middle).min_by(order) {
        return Some(rim);
    }
    // Bodies that no edge links are closed each alone, so a body that only stands
    // near the sheet does not count. Then the whole mesh: a thin skin has no such edge.
    let groups = linked(&facets, &busy);
    let is_whole = matches!(&groups[..], [one] if one.len() == facets.len());
    let alone = groups.into_iter().find_map(|group| sheet::free_on_both_sides(group, tol));
    if alone.is_some() || is_whole {
        return alone;
    }
    sheet::free_on_both_sides(facets, tol)
}

#[cfg(test)]
#[path = "open_edge_tests.rs"]
mod tests;
