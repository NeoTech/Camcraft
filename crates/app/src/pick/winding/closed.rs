//! Is a mesh surely closed, and which bodies does it have (#9252, #9293)? The gaps
//! up to a tolerance are closed first (`heal`): a T-vertex is no hole. Each body
//! must then be closed, with all its facets outward or all inward. A missing face,
//! a face with a copy of itself, and a body that is there two times all fail.
//!
//! Provenance: the closed, consistently oriented mesh test of `winding` (its
//! sources are named there); our own code, no vendor material.

use std::collections::HashMap;

use super::{BodyWinding, EdgeUse, WELD_TOL_MM, Welder, healed, root, union, winding_of};
use crate::geometry::Triangle;

/// The closed bodies of `tris`, with the gaps up to `tol` closed; `None` where
/// `tris` is not surely closed, or has no body.
///
/// #9348: when the whole-mesh check rejects because closed bodies meet only
/// along a shared edge (no coplanar wall, which `shared_edge::solids_touch`
/// flags non-manifold), split over plain edges only and accept iff every
/// shared edge is balanced with each touching component using it once each way
/// and every component is individually a single closed outward/inside-out body.
pub(crate) fn closed_bodies(tris: &[Triangle], tol: f64) -> Option<Vec<Vec<Triangle>>> {
    let whole = healed(tris, tol);
    let read = winding_of(&whole.facets);
    if !read.bodies.is_empty() && read.bodies.iter().all(|b| matches!(b, BodyWinding::Outward | BodyWinding::InsideOut)) {
        let mut out = vec![Vec::new(); read.bodies.len()];
        for (f, body) in whole.facets.iter().zip(&read.facet_body) {
            // A facet with no body has collapsed: its sides cancel.
            if let Some(b) = body.and_then(|b| out.get_mut(b as usize)) {
                b.push(*f);
            }
        }
        return Some(out);
    }
    edge_touching_closed_bodies(&whole.facets)
}

fn edge_touching_closed_bodies(tris: &[Triangle]) -> Option<Vec<Vec<Triangle>>> {
    let n = tris.len();
    if n == 0 || n > u32::MAX as usize {
        return None;
    }
    let mut welder = Welder::with(WELD_TOL_MM);
    let mut keys: Vec<Option<[u32; 3]>> = Vec::with_capacity(n);
    for t in tris {
        let k = welder.corners(t);
        keys.push(k.filter(|[a, b, c]| a != b && b != c && c != a));
    }
    let mut parent: Vec<u32> = (0..n as u32).collect();
    let mut edges: HashMap<(u32, u32), EdgeUse> = HashMap::new();
    for (i, k) in keys.iter().enumerate() {
        let Some([a, b, c]) = k else { continue };
        let i = i as u32;
        for (p, q) in [(*a, *b), (*b, *c), (*c, *a)] {
            let (lo, hi, fwd) = if p < q { (p, q, true) } else { (q, p, false) };
            let e = edges.entry((lo, hi)).or_insert(EdgeUse { fwd: 0, bwd: 0, facet: i });
            if fwd {
                e.fwd = e.fwd.saturating_add(1);
            } else {
                e.bwd = e.bwd.saturating_add(1);
            }
        }
    }
    if !edges.values().any(|e| e.fwd.saturating_add(e.bwd) > 2) {
        return None;
    }
    for (i, k) in keys.iter().enumerate() {
        let Some([a, b, c]) = *k else { continue };
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let Some(e) = edges.get(&if p < q { (p, q) } else { (q, p) }) else { continue };
            if e.fwd.saturating_add(e.bwd) <= 2 {
                union(&mut parent, e.facet, i as u32);
            }
        }
    }
    let mut on: HashMap<(u32, u32), Vec<(u32, bool)>> = HashMap::new();
    for (i, k) in keys.iter().enumerate() {
        let Some([a, b, c]) = *k else { continue };
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let key = if p < q { (p, q) } else { (q, p) };
            if edges.get(&key).is_some_and(|e| e.fwd.saturating_add(e.bwd) > 2) {
                on.entry(key).or_default().push((i as u32, p < q));
            }
        }
    }
    // Every shared edge must be balanced and used exactly once each way by
    // every plain-edge component that meets it.
    let mut counts: HashMap<u32, (u32, u32)> = HashMap::new();
    for uses in on.values() {
        let total = uses.len();
        let fwd = uses.iter().filter(|(_, f)| *f).count();
        if total < 4 || !total.is_multiple_of(2) || fwd * 2 != total {
            return None;
        }
        counts.clear();
        for &(i, f) in uses {
            let r = root(&mut parent, i);
            let slot = counts.entry(r).or_insert((0, 0));
            if f {
                slot.0 = slot.0.saturating_add(1);
            } else {
                slot.1 = slot.1.saturating_add(1);
            }
        }
        if !counts.values().all(|&(f, b)| f == 1 && b == 1) {
            return None;
        }
    }
    let mut body_of_root: HashMap<u32, usize> = HashMap::new();
    let mut out: Vec<Vec<Triangle>> = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        if k.is_none() {
            continue;
        }
        let r = root(&mut parent, i as u32);
        let idx = *body_of_root.entry(r).or_insert_with(|| {
            let next = out.len();
            out.push(Vec::new());
            next
        });
        out[idx].push(tris[i]);
    }
    if out.is_empty() {
        return None;
    }
    for body in &out {
        let w = winding_of(body);
        if w.bodies.len() != 1 || !matches!(w.bodies[0], BodyWinding::Outward | BodyWinding::InsideOut) {
            return None;
        }
    }
    Some(out)
}
