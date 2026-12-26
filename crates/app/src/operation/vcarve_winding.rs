//! The winding law of a V-Carve source (#9200). The rules of #9097 and #9170
//! find an engraving by the faces that look up. A floor whose facets are
//! wound inwards looks down, so it is not found, and the carve cuts the
//! finished land. So a body that the carve reaches must tell its outside:
//! closed, and wound outwards. Each other body is refused by name.
//!
//! The law comes after the other rules: where they see the engraving, their
//! words say more.
//!
//! Each solid of a STEP file is read alone, as the section reads it (#917):
//! two solids that meet at one edge are two closed bodies, not one with a
//! fault. The floor of an engraving is in the same solid as its walls, so
//! that reading does not hide it.
//!
//! The shell of a closed hollow space is wound inwards by right. Under Bottom
//! the carve does not reach it, so it is not judged. Over Bottom the carve
//! goes into it, so it is refused as an inward shell.
//!
//! Two things look like a fault and are none:
//!
//! - **A gap that no cutter sees.** The gaps are closed first
//!   (`pick::winding::healed`), and the winding is read again. An inward floor
//!   that is cut loose then reads as wound both ways.
//! - **A loose fragment with no volume** beside a closed body. It has no
//!   outside. It is read as a floor from its two sides: one that the rule of
//!   the flat floor then finds is refused.
//!
//! Provenance: our own glue over `pick::winding` (its head names its
//! sources). No vendor material consulted.

use std::collections::HashSet;
use std::ops::Range;

use crate::geometry::{Point3, Triangle};
use crate::mesh_solids;
use crate::pick::winding::{BodyWinding, healed, verdict_for, winding_of};

use super::super::GenError;

/// The gaps that are closed before a body is refused, mm: first the seam of
/// an import, then half of the least floor depth that `carving_shape` reads.
const GAPS: [f64; 2] = [1e-4, 0.005];

/// The least share of the normal of a level plane along Z (0.1 degree), as
/// `carving_shape` reads a flat floor.
const LEVEL: f64 = 0.999_998_5;

/// Refuses `facets` when a body with a facet that `reached` accepts does not
/// tell its outside. `solids` are the ranges of the facets that are a solid
/// each; ranges that do not tile the facets are not used. `hides` says
/// whether these flat floors, which look up, are finished faces that the carve
/// cuts.
///
/// # Errors
/// [`GenError::Invalid`] with what is wrong with the body, and the ways out.
pub(super) fn tells_outside(
    facets: &[Triangle],
    solids: &[Range<usize>],
    reached: impl Fn(&Triangle) -> bool,
    hides: impl Fn(&[Triangle]) -> bool,
) -> Result<(), GenError> {
    let alone: Vec<&[Triangle]> = if mesh_solids::tiles(solids, facets.len()) {
        solids.iter().filter_map(|r| facets.get(r.clone())).collect()
    } else {
        vec![facets]
    };
    let Some(why) = alone.into_iter().find_map(|solid| fault_of(solid, &reached, &hides)) else { return Ok(()) };
    Err(GenError::Invalid(format!(
        "V-Carve finds an engraving in a model by the side of each facet that is outside, and the model has a body {why}, so an engraving in it can be missed and its finished top face cut - repair the mesh or export the model again, pick the edges of the engraving, or (also on a tilted plane) use a model of only the letters, with a closed mesh, as the source"
    )))
}

/// What is wrong with the worst reached body of `solid`; None when no body
/// is reached, or each one tells its outside.
fn fault_of(
    solid: &[Triangle],
    reached: impl Fn(&Triangle) -> bool,
    hides: impl Fn(&[Triangle]) -> bool,
) -> Option<&'static str> {
    let which: Vec<u32> = (0u32..).zip(solid).filter(|(_, t)| reached(t)).map(|(i, _)| i).collect();
    if which.is_empty() {
        return None;
    }
    let mut verdict = judge(solid, &which, &hides);
    for gap in GAPS {
        // A closed body tells its fault: no gap hides a side.
        if matches!(verdict, Some(BodyWinding::Outward | BodyWinding::Mixed)) {
            break;
        }
        let whole = healed(solid, gap);
        let which: Vec<u32> =
            (0u32..).zip(&whole.of).filter(|(_, of)| which.binary_search(of).is_ok()).map(|(i, _)| i).collect();
        verdict = judge(&whole.facets, &which, &hides);
    }
    fault(verdict)
}

/// The worst verdict over the bodies of the facets `which`. A harmless loose
/// fragment reads as [`BodyWinding::Outward`]. A level one counts also when it
/// is not in `which`: the rule of the flat floor reads under Bottom too.
fn judge(tris: &[Triangle], which: &[u32], hides: impl Fn(&[Triangle]) -> bool) -> Option<BodyWinding> {
    let read = winding_of(tris);
    let loose = |v: &BodyWinding| matches!(v, BodyWinding::Open | BodyWinding::Flat);
    let worst = verdict_for(&read, which);
    let faulty = !worst.as_ref().is_some_and(|v| loose(v) || *v == BodyWinding::Outward);
    if faulty || !read.bodies.contains(&BodyWinding::Outward) || !read.bodies.iter().any(loose) {
        return worst;
    }
    let mut shells: Vec<Vec<Triangle>> = vec![Vec::new(); read.bodies.len()];
    for (t, b) in tris.iter().zip(&read.facet_body) {
        if let Some(shell) = b.and_then(|b| shells.get_mut(b as usize)) {
            shell.push(*t);
        }
    }
    let asked: HashSet<u32> =
        which.iter().filter_map(|i| read.facet_body.get(*i as usize).copied().flatten()).collect();
    let mut floors = Vec::new();
    for ((b, shell), v) in (0u32..).zip(&shells).zip(&read.bodies) {
        if !loose(v) {
            continue;
        }
        match floors_of(shell) {
            Some((own, level)) if level || asked.contains(&b) => floors.extend(own),
            // One that is not in one plane can be a solid with a hole.
            None if asked.contains(&b) => return worst,
            _ => {}
        }
    }
    Some(if !floors.is_empty() && hides(&floors) { BodyWinding::Open } else { BodyWinding::Outward })
}

/// The facets of a body in one plane, each laid flat at its lowest corner and
/// turned to look up, and whether that plane is level. None for a body that is
/// not in one plane: it can be a solid with a hole in its shell.
fn floors_of(body: &[Triangle]) -> Option<(Vec<Triangle>, bool)> {
    let normal = |t: &Triangle| (t.b - t.a).cross(t.c - t.a);
    let widest = body.iter().max_by(|a, b| normal(a).dot(normal(a)).total_cmp(&normal(b).dot(normal(b))))?;
    let (n, o) = (normal(widest), widest.a);
    let len = n.dot(n).sqrt();
    let flat = |p: Point3| (p - o).dot(n).abs() <= GAPS[1] * len;
    if !body.iter().all(|t| [t.a, t.b, t.c].into_iter().all(flat)) {
        return None;
    }
    let lay = |t: &Triangle| {
        let z = t.a.z.min(t.b.z).min(t.c.z);
        let [a, b, c] = [t.a, t.b, t.c].map(|p| Point3::new(p.x, p.y, z));
        if normal(t).z < 0.0 { Triangle::new(a, c, b) } else { Triangle::new(a, b, c) }
    };
    Some((body.iter().map(lay).collect(), n.z.abs() >= LEVEL * len))
}

/// What is wrong with a body of this winding; None when it tells its outside.
fn fault(v: Option<BodyWinding>) -> Option<&'static str> {
    Some(match v {
        Some(BodyWinding::Outward) => return None,
        Some(BodyWinding::Mixed) => "with facets that are wound both ways",
        Some(BodyWinding::InsideOut) => "that is wound inside-out (a closed hollow space over Bottom of Part Z reads so too: set Bottom above it)",
        Some(BodyWinding::Open) => "with an open shell",
        Some(BodyWinding::NonManifold) => "with an edge that more than two facets share",
        Some(BodyWinding::Flat) => "with no volume",
        None => "with no readable facet",
    })
}
