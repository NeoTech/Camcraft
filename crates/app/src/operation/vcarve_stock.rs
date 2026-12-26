//! The source law of a V-Carve of the stock (#9170). A box stock has no
//! engraving, so #9097 passes it, and the carve covers the whole stock. When
//! an engraved part stands in that stock, the carve cuts the finished land of
//! the part. So each part of the setup that the carve can reach is read with
//! the rule of #9097 too, and an engraved or a stepped one is refused by name.
//!
//! That rule reads flat floors, so it says nothing of an engraving in a top
//! that slopes or is round. A part with such a face above Bottom is refused
//! too: only a part with a flat top is carved.
//!
//! The two rules read which side of a facet is outside, so a body over Bottom
//! that does not tell it is refused last (#9200, `vcarve_winding`).
//!
//! A part that the carve cannot touch is not read: it is under Bottom, or
//! beside the stock. A part that lies under Top, and above Bottom, is read at
//! its own top.
//!
//! Provenance: our own glue over `machining2d::carving_shape` (its head names
//! its sources). No vendor material consulted.

use std::hash::{Hash, Hasher};

use flecs_ecs::prelude::{Entity, World};

use super::super::material::{material_of, section};
use super::super::{GenError, OpParams, SrcRef, fold_height};
use crate::cl::TiltedFrame;
use crate::geo2d::Region;
use crate::geometry::Triangle;
use crate::{machining2d, model, setup_align, stock_source};

/// A part whose top is over Bottom by no more than this is not cut, mm: the
/// float noise of an import.
const TOUCH: f64 = 1e-6;
/// The share of a facet's normal along Z, up or down, between a wall and a
/// flat face (0.1 degree from each, as `machining2d::carving_shape` reads a flat floor).
const LEANS: std::ops::Range<f64> = 0.001_745..0.999_998_5;

/// The parts that stand in the setup, by name: the set of
/// `setup_align::parts_facets_in`, one at a time.
fn parts(world: &World) -> Vec<(String, Entity)> {
    let skip = stock_source::stock_only_model(world);
    model::model_entities(world).into_iter().filter(|(_, e)| stock_source::judged(world, e, skip)).collect()
}

/// Refuses by name a V-Carve of the stock over an engraved or a stepped part,
/// or over one whose top is not flat or whose winding tells no outside.
/// `top` is the resolved Top of Part Z. Each other kind and source passes.
///
/// # Errors
/// The refusal of `machining2d::carving_shape`, and the errors of a mesh that
/// has no section, each with the name of the part.
pub(in crate::operation) fn check(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    params: &OpParams,
    frame: Option<&TiltedFrame>,
    top: f64,
) -> Result<(), GenError> {
    let (OpParams::VCarve { bottom_z, .. }, Some(SrcRef::Stock)) = (params, src) else {
        return Ok(());
    };
    let oz = frame.map_or(0.0, |f| f.origin.z);
    let local = |f: Vec<Triangle>| match frame {
        Some(t) => t.local_facets(&f),
        None => f,
    };
    // A height that does not resolve is refused by the generator. Until then
    // each part counts.
    let bottom = fold_height(world, setup, src, frame, *bottom_z).map(|b| b - oz);
    // The solid that the generator cuts: for a carried stock its box.
    let stock = material_of(world, setup, &SrcRef::Stock).ok().and_then(|m| span(&local(m.facets)));
    for (name, e) in parts(world) {
        let Some(facets) = setup_align::facets_in(world, &e, setup).map(local) else { continue };
        let Some(own) = span(&facets) else { continue };
        let under = bottom.is_some_and(|b| own.1[2] <= b + TOUCH);
        let beside = stock.is_some_and(|s| (0..2).any(|i| own.1[i] <= s.0[i] || own.0[i] >= s.1[i]));
        if under || beside {
            continue;
        }
        let z = (top - oz).min(own.1[2]);
        // No section there (a pointed top): each flat floor under it counts.
        let solids = crate::mesh_solids::of(world, &e);
        let judged = match section(&facets, &solids, z) {
            Err(GenError::Empty(_)) => Ok(Region::default()),
            other => other,
        }
        .and_then(|outline| machining2d::carving_shape(&facets, &outline, z))
        .and_then(|()| flat_top(&facets, bottom))
        .and_then(|()| super::winding::tells_outside(&facets, &solids, |t| over(t, bottom)));
        let part = format!("the source is the stock, and the part '{name}' stands in it (read with Top at Z {:.3})", z + oz);
        judged.map_err(|e| match e {
            GenError::Invalid(why) => GenError::Invalid(format!("{part}: {why}")),
            GenError::Model(why) => GenError::Model(format!("{part}: {why}")),
            GenError::Geo(why) => GenError::Invalid(format!("{part}: {why}")),
            other => other,
        })?;
    }
    Ok(())
}

/// Whether the carve down to `bottom` reaches `t`. Each facet counts where
/// Bottom does not resolve.
fn over(t: &Triangle, bottom: Option<f64>) -> bool {
    bottom.is_none_or(|b| t.a.z.max(t.b.z).max(t.c.z) > b + TOUCH)
}

/// Refuses a part with a face that leans over `bottom`. Which side of the face
/// is outside is not read: a mesh can be wound the wrong way.
fn flat_top(facets: &[Triangle], bottom: Option<f64>) -> Result<(), GenError> {
    let leans = |t: &Triangle| {
        let n = (t.b - t.a).cross(t.c - t.a);
        let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
        len > 0.0 && LEANS.contains(&(n.z.abs() / len)) && over(t, bottom)
    };
    if facets.iter().any(leans) {
        return Err(GenError::Invalid(
            "V-Carve of the stock reaches a sloped or a round face of this part, and it would cut that finished face - set Bottom of Part Z above the part, pick the edges of the engraving, or (also on a tilted plane) use a model of only the letters as the source".into(),
        ));
    }
    Ok(())
}

/// The lowest and the highest corner of `facets`.
fn span(facets: &[Triangle]) -> Option<([f64; 3], [f64; 3])> {
    let b = setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    Some(([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]))
}

/// The stamp term of [`check`]: a V-Carve of the stock reads the parts, so
/// their poses and shapes are its inputs. Each other operation writes nothing.
/// The parts are digested in the order of their hashes: neither the order of
/// the rows nor a new name makes the path stale.
pub(in crate::operation) fn stamp(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut impl Hasher) {
    if !matches!((params, src), (OpParams::VCarve { .. }, SrcRef::Stock)) {
        return;
    }
    let mut digests: Vec<u64> = parts(world)
        .iter()
        .filter_map(|(_, e)| {
            let shape = model::geometry_signature(world, e)?;
            let at = setup_align::pose_in(world, e, setup).unwrap_or_default();
            let mut one = std::hash::DefaultHasher::new();
            shape.hash(&mut one);
            for v in [at.pos.x, at.pos.y, at.pos.z, at.rot[0], at.rot[1], at.rot[2], at.rot[3]] {
                one.write(&v.to_bits().to_le_bytes());
            }
            Some(one.finish())
        })
        .collect();
    digests.sort_unstable();
    h.write(b"v-carve-stock-parts-9170");
    digests.hash(h);
}
