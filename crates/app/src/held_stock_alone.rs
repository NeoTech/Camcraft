//! Closed bodies of the surface of an uncut stock (#9505): what a removal of a small
//! grip word proves from the model itself.
//! Provenance: our own design; two facets of one body share an edge that only these two
//! have (#8587), and the labelling is the union-find of the piece module.

use std::collections::BTreeMap;
use std::sync::Arc;

use camcraft_sim::fixture_mesh::FixtureMesh;

use super::super::{Held, Kept, TOL, Uncut};
use super::{Spans, root};
use crate::geometry::{Aabb, Point3, Triangle};
use crate::stock_sim::Body;

/// What only the small grip reads of an uncut stock of more pieces in its columns
/// (decision 8284293161: no hold reads it).
pub(in crate::held_stock) enum Small {
    /// Its closed surface is one body: a rib that no column joins is no scrap.
    OneBody(Uncut),
    /// It is bodies that stand apart: the one with the part. The small grip reads it
    /// only for the question if a word goes ([`Held::with_the_body_alone`]).
    Apart(Arc<(Uncut, FixtureMesh)>),
    /// A surface and its solid that the small grip reads by themselves: a model inside
    /// out turned right, and the body of [`Small::Apart`] for that question.
    Alone(Arc<(Uncut, FixtureMesh)>),
}

type Corner = [u64; 3];

/// The bodies of `facets`, each as the facets of it; `None` when the surface is not
/// closed with all facets of a body turned the same way: each edge is then not of two
/// facets that run along it against each other. A facet with two corners in one place
/// has no side and is left out.
fn closed_bodies(facets: &[Triangle]) -> Option<Vec<Vec<usize>>> {
    let corner = |p: Point3| -> Corner { [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits()) };
    let mut edges = BTreeMap::<(Corner, Corner), Vec<(usize, bool)>>::new();
    let mut real = Vec::new();
    for (k, t) in facets.iter().enumerate() {
        let [a, b, c] = [corner(t.a), corner(t.b), corner(t.c)];
        if a == b || b == c || c == a {
            continue;
        }
        real.push(k);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            edges.entry((p.min(q), p.max(q))).or_default().push((k, p < q));
        }
    }
    let mut up: Vec<usize> = (0..facets.len()).collect();
    for two in edges.values() {
        let [(a, ahead), (b, back)] = two[..] else { return None };
        if ahead == back {
            return None;
        }
        let (a, b) = (root(&mut up, a), root(&mut up, b));
        if let Some(r) = up.get_mut(a.max(b)) {
            *r = a.min(b);
        }
    }
    let mut bodies = BTreeMap::<usize, Vec<usize>>::new();
    for k in real {
        bodies.entry(root(&mut up, k)).or_default().push(k);
    }
    (!bodies.is_empty()).then(|| bodies.into_values().collect())
}

/// The box round these facets.
fn bounds(facets: &[Triangle]) -> Option<Aabb> {
    let mut all = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let first = all.next()?;
    Some(all.fold(Aabb { min: first, max: first }, |b, p| Aabb {
        min: Point3::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z)),
        max: Point3::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z)),
    }))
}

/// Six times the volume that the facets enclose: under 0 when they look inward.
fn volume6(facets: &[Triangle]) -> f64 {
    let Some(o) = facets.first().map(|t| t.a) else { return 0.0 };
    let from = |p: Point3| (p.x - o.x, p.y - o.y, p.z - o.z);
    facets
        .iter()
        .map(|t| {
            let (a, b, c) = (from(t.a), from(t.b), from(t.c));
            a.0 * (b.1 * c.2 - b.2 * c.1) + a.1 * (b.2 * c.0 - b.0 * c.2) + a.2 * (b.0 * c.1 - b.1 * c.0)
        })
        .sum()
}

/// `facets` turned right, where they are one closed body with each facet turned inward.
/// `None` for each other surface: it is read as it is.
pub(super) fn turned_out(facets: &[Triangle]) -> Option<Small> {
    // The cheap question first: a model the right way round is asked no more.
    let volume = volume6(facets);
    if !volume.is_finite() || volume >= 0.0 || !closed_bodies(facets).is_some_and(|b| b.len() == 1) {
        return None;
    }
    let out: Vec<Triangle> = facets.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
    let solid = FixtureMesh::build(&out).ok()?;
    Some(Small::Alone(Arc::new((Uncut::Mesh(out), solid))))
}

/// The one body of `facets` that holds all the material of `columns`, read by itself.
/// `None`, and the columns decide as before, unless the surface is closed bodies whose
/// boxes all stand apart: bodies that touch, overlap or lie in one another may carry
/// each other.
pub(super) fn body_with(facets: &[Triangle], columns: &[Spans], body: &Body) -> Option<Small> {
    let of = |ids: &Vec<usize>| ids.iter().filter_map(|&k| facets.get(k).copied()).collect::<Vec<_>>();
    let bodies: Vec<Vec<Triangle>> = closed_bodies(facets)?.iter().map(of).collect();
    let boxes: Vec<Aabb> = bodies.iter().map(|b| bounds(b)).collect::<Option<_>>()?;
    let apart = |a: &Aabb, b: &Aabb| {
        let far = |lo: f64, hi: f64, from: f64, to: f64| hi + TOL < from || to + TOL < lo;
        far(a.min.x, a.max.x, b.min.x, b.max.x) || far(a.min.y, a.max.y, b.min.y, b.max.y) || far(a.min.z, a.max.z, b.min.z, b.max.z)
    };
    if boxes.len() < 2 || boxes.iter().enumerate().any(|(i, a)| boxes.iter().skip(i + 1).any(|b| !apart(a, b))) {
        return None;
    }
    let d = &body.dex;
    let within = |v: f64, lo: f64, hi: f64| v >= lo - TOL && v <= hi + TOL;
    let holds = |b: &Aabb| {
        columns.iter().enumerate().all(|(k, spans)| {
            let c = d.center(k % d.nx, k / d.nx);
            spans.iter().all(|s| within(c.x, b.min.x, b.max.x) && within(c.y, b.min.y, b.max.y) && within(s.0, b.min.z, b.max.z) && within(s.1, b.min.z, b.max.z))
        })
    };
    let mine: Vec<usize> = (0..boxes.len()).filter(|&i| boxes.get(i).is_some_and(holds)).collect();
    let [one] = mine[..] else { return None };
    let own = bodies.into_iter().nth(one).filter(|b| volume6(b) > 0.0)?;
    let solid = FixtureMesh::build(&own).ok()?;
    Some(Small::Apart(Arc::new((Uncut::Mesh(own), solid))))
}

impl Held {
    /// Are the side faces exact that the small grip reads?
    pub(crate) fn reads_exact(&self) -> bool {
        self.exact() || matches!(self.kept.small, Some(Small::Alone(..)))
    }

    /// This stock with the small grip read on the body with the part by itself; `None`
    /// where it is not bodies that stand apart.
    pub(crate) fn with_the_body_alone(&self) -> Option<Held> {
        let Some(Small::Apart(own)) = &self.kept.small else { return None };
        let k = &self.kept;
        let small = Some(Small::Alone(own.clone()));
        let kept = Kept { body: k.body.clone(), columns: k.columns.clone(), pieces: k.pieces, cut: k.cut, whole: None, small };
        Some(Held { kept: Arc::new(kept), from: self.from.clone(), raw_low: self.raw_low, own: self.own, pieces: self.pieces, tol: self.tol })
    }

    /// The surface that the small grip reads; `None` where none is known.
    pub(in crate::held_stock) fn surface_read(&self) -> Option<&Uncut> {
        match &self.kept.small {
            Some(Small::Alone(own)) => Some(&own.0),
            Some(Small::OneBody(all)) => self.kept.whole.as_ref().or(Some(all)),
            Some(Small::Apart(_)) | None => self.kept.whole.as_ref(),
        }
    }

    /// The facets of the whole uncut stock; `None` for a box, where no surface is
    /// known, and where the small grip reads only one body of it.
    pub(crate) fn surface_facets(&self) -> Option<&[Triangle]> {
        match self.surface_read().filter(|_| !matches!(self.kept.small, Some(Small::Alone(..))))? {
            Uncut::Mesh(all) => Some(all),
            Uncut::Box(_) => None,
        }
    }

    /// Is that surface one closed body with all facets turned the same way?
    pub(crate) fn surface_is_one_body(&self) -> bool {
        self.surface_facets().and_then(closed_bodies).is_some_and(|b| b.len() == 1)
    }
}
