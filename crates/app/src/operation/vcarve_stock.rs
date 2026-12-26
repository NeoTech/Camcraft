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
//! The rule of #9097 reads which side of a facet is outside, so a body over
//! Bottom that does not tell it is refused last (#9200, `vcarve_winding`). The
//! source itself, a whole model or a stock with the shape of a model, is
//! judged here in the same way.
//!
//! A part that the carve cannot touch is not read: it is under Bottom, or
//! beside the stock (with picks: beside the area that they enclose). A part that lies under Top, and above Bottom, is read at
//! its own top.
//!
//! Picks on the stock (#9193), for example its top face, carve only the area
//! that they enclose. When that area covers land of the part, the same rules
//! hold. A flat floor in the area that is under Top and above Bottom is a
//! finished face that the carve goes through, so it is refused: Bottom at that
//! floor carves. When the area covers no land of the part, a steep face in a
//! recess of that part (the edges of the engraving) is a wall of the
//! engraving, and it is carved. A flatter one is a finished floor. No rule
//! for such an area reads which side is outside, so #9200 does not judge it.
//!
//! Provenance: our own glue over `machining2d::carving_shape` (its head names
//! its sources). No vendor material consulted.

use std::hash::{Hash, Hasher};
use std::ops::Range;

use flecs_ecs::prelude::{Entity, World};

use super::super::material::{material_of, section};
use super::super::{GenError, GeoSel, OpParams, SrcRef, fold_height};
use crate::cl::TiltedFrame;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Triangle;
use crate::{machining2d, model, setup_align, stock_source};

/// A part whose top is over Bottom by no more than this is not cut, mm: the
/// float noise of an import.
const TOUCH: f64 = 1e-6;
/// How far inside its edge a picked area is read, mm: an edge that lies on an
/// edge of the part leaves slivers on the grid.
const EDGE: f64 = 0.005;
/// The section of a part is read this far under Top, mm: Top can lie in the
/// plane of a flat face. A face nearer than this to Top is at Top.
const UNDER: f64 = 1e-3;
/// The share of a facet's normal along Z, up or down, between a wall and a
/// flat face (0.1 degree from each, as `machining2d::carving_shape` reads a flat floor).
const LEANS: Range<f64> = 0.001_745..0.999_998_5;
/// The same share for the flattest wall that counts as a wall of an engraving:
/// 30 degrees from flat, the flank of a V-bit of 120 degrees. A flatter face
/// is a floor.
const WALL: f64 = 0.867;
/// What the carve does to a face that leans, and the way out.
const LEANING: &str = "V-Carve of the stock reaches a sloped or a round face of this part, and it would cut that finished face - set Bottom of Part Z above the part, pick the edges of the engraving, or (also on a tilted plane) use a model of only the letters as the source";
/// The same in a recess, where the edges are picked already.
const LEANING_FLOOR: &str = "the picked recess has a sloped or a round floor over Bottom of Part Z, and the V-Carve would cut that finished face - set Bottom of Part Z above that floor, or use a model of only the letters as the source";

/// The parts that stand in the setup, by name: the set of
/// `setup_align::parts_facets_in`, one at a time.
fn parts(world: &World) -> Vec<(String, Entity)> {
    let skip = stock_source::stock_only_model(world);
    model::model_entities(world).into_iter().filter(|(_, e)| stock_source::judged(world, e, skip)).collect()
}

/// Refuses by name a V-Carve of the stock over an engraved or a stepped part,
/// or over one whose top is not flat or whose winding tells no outside.
/// `top` is the resolved Top of Part Z. The source itself, a stock or a whole
/// model, must tell its outside too (#9200). Each other kind and source passes.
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
    let (OpParams::VCarve { .. }, Some(source)) = (params, src) else { return Ok(()) };
    match source {
        SrcRef::Stock => judge(world, setup, source, params, frame, top, None)?,
        SrcRef::Entity(_) => {}
        SrcRef::Selection(_) => return Ok(()),
    }
    source_tells_outside(world, setup, source, params, frame, top)
}

/// The rule of #9200 for the source itself. The region is built after this, so
/// a source that has no section, or is no carving shape, is refused here with
/// the words of that rule.
fn source_tells_outside(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    frame: Option<&TiltedFrame>,
    top: f64,
) -> Result<(), GenError> {
    let OpParams::VCarve { bottom_z, .. } = params else { return Ok(()) };
    // The generator refuses a source that it cannot read.
    let Ok(m) = material_of(world, setup, src) else { return Ok(()) };
    let facets = match frame {
        Some(f) => f.local_facets(&m.facets),
        None => m.facets,
    };
    let oz = frame.map_or(0.0, |f| f.origin.z);
    let bottom = fold_height(world, setup, Some(src), frame, *bottom_z).map(|b| b - oz);
    let z = top - oz;
    let shape = |read: &[Triangle]| machining2d::carving_shape(read, &section(&facets, &m.bodies, z)?, z);
    let reached = |t: &Triangle| over(t, bottom) && t.a.z.min(t.b.z).min(t.c.z) < z;
    super::winding::tells_outside(&facets, &m.bodies, reached, |floors| shape(floors).is_err())
        .or_else(|why| shape(&facets).and(Err(why)))
}

/// Whether one of `items` is a pick on the stock of the setup.
pub(in crate::operation) fn on_stock(world: &World, setup: Option<&str>, items: &[GeoSel]) -> bool {
    let stock = crate::setup::stock_entity_name(world, setup);
    items.iter().any(|g| g.entity == stock)
}

/// [`check`] for a V-Carve with a pick on the stock (#9193): `area` is what
/// the picks enclose. Each other kind, and picks on other entities only, pass.
/// No tilted plane comes here: it takes no picks.
///
/// # Errors
/// As [`check`], and a region error of the picked area.
pub(in crate::operation) fn check_picks(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    params: &OpParams,
    area: &Region,
) -> Result<(), GenError> {
    let OpParams::VCarve { top_z, .. } = params else { return Ok(()) };
    if !on_stock(world, setup, items) {
        return Ok(());
    }
    let src = SrcRef::Selection(items.to_vec());
    // The generator refuses a Top that does not resolve.
    let Some(top) = fold_height(world, setup, Some(&src), None, *top_z) else { return Ok(()) };
    let inner = area.offset(-EDGE)?;
    judge(world, setup, &src, params, None, top, Some(&inner))
}

/// Judges each part that the carve can reach. `picked` is the area of the
/// picks, read [`EDGE`] inside its edge; without it the whole stock is carved.
fn judge(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    frame: Option<&TiltedFrame>,
    top: f64,
    picked: Option<&Region>,
) -> Result<(), GenError> {
    let OpParams::VCarve { bottom_z, .. } = params else { return Ok(()) };
    let what = if picked.is_some() { "a pick is on the stock" } else { "the source is the stock" };
    let oz = frame.map_or(0.0, |f| f.origin.z);
    let local = |f: Vec<Triangle>| match frame {
        Some(t) => t.local_facets(&f),
        None => f,
    };
    // A height that does not resolve is refused by the generator. Until then
    // each part counts.
    let bottom = fold_height(world, setup, Some(src), frame, *bottom_z).map(|b| b - oz);
    // The solid that the generator cuts: for a carried stock its box.
    let stock = material_of(world, setup, &SrcRef::Stock).ok().and_then(|m| span(&local(m.facets)));
    for (name, e) in parts(world) {
        let Some(facets) = setup_align::facets_in(world, &e, setup).map(local) else { continue };
        let Some(own) = span(&facets) else { continue };
        let under = bottom.is_some_and(|b| own.1[2] <= b + TOUCH);
        let apart = |lo: [f64; 2], hi: [f64; 2]| (0..2).any(|i| own.1[i] <= lo[i] || own.0[i] >= hi[i]);
        let beside = stock.is_some_and(|s| apart([s.0[0], s.0[1]], [s.1[0], s.1[1]]));
        // Picks carve what they enclose, also beside the stock.
        let clear = match picked {
            Some(area) => area.bounds().is_none_or(|(lo, hi)| apart([lo.x, lo.y], [hi.x, hi.y])),
            None => beside,
        };
        if under || clear {
            continue;
        }
        let z = (top - oz).min(own.1[2]);
        let bodies = crate::mesh_solids::of(world, &e);
        let judged = match picked {
            Some(area) => under_picks(&facets, &bodies, area, bottom, z),
            None => outline_at(&facets, &bodies, z).and_then(|outline| {
                machining2d::carving_shape(&facets, &outline, z)?;
                flat_top(&facets, bottom, None, LEANS.start, LEANING)?;
                tells_outside(&facets, &bodies, bottom, &outline, z)
            }),
        };
        judged.map_err(|e| {
            let place = if beside { "beside" } else { "in" };
            let part = format!("{what}, and the part '{name}' stands {place} it (read with Top at Z {:.3})", z + oz);
            match e {
                GenError::Invalid(why) => GenError::Invalid(format!("{part}: {why}")),
                GenError::Model(why) => GenError::Model(format!("{part}: {why}")),
                GenError::Geo(why) => GenError::Invalid(format!("{part}: {why}")),
                other => other,
            }
        })?;
    }
    Ok(())
}

/// Whether the carve down to `bottom` reaches `t`. Each facet counts where
/// Bottom does not resolve.
fn over(t: &Triangle, bottom: Option<f64>) -> bool {
    bottom.is_none_or(|b| t.a.z.max(t.b.z).max(t.c.z) > b + TOUCH)
}

/// The rule of #9200 for a part with the section `land` at `z`.
fn tells_outside(facets: &[Triangle], bodies: &[Range<usize>], bottom: Option<f64>, land: &Region, z: f64) -> Result<(), GenError> {
    let hides = |floors: &[Triangle]| machining2d::carving_shape(floors, land, z).is_err();
    super::winding::tells_outside(facets, bodies, |t| over(t, bottom), hides)
}

/// The section of a part at `z`. None there (a pointed top): each flat floor
/// under it counts.
fn outline_at(facets: &[Triangle], bodies: &[Range<usize>], z: f64) -> Result<Region, GenError> {
    match section(facets, bodies, z) {
        Err(GenError::Empty(_)) => Ok(Region::default()),
        other => other,
    }
}

/// Judges one part under the picked `area`, with Top at `z`. No tilted plane
/// comes here, so the heights are those of the setup.
fn under_picks(
    facets: &[Triangle],
    bodies: &[Range<usize>],
    area: &Region,
    bottom: Option<f64>,
    z: f64,
) -> Result<(), GenError> {
    let land = outline_at(facets, bodies, z - UNDER)?;
    let on_land = !area.intersect(&land)?.is_empty();
    if on_land {
        machining2d::carving_shape(facets, &land, z)?;
    }
    if let Some(floor) = highest_floor(facets, area, bottom, z)? {
        return Err(GenError::Invalid(format!(
            "the picked area has a finished floor at Z {floor:.3}, and Bottom of Part Z is under it, so the V-Carve would cut that floor - set Bottom of Part Z to that floor, or use a model of only the letters as the source"
        )));
    }
    if on_land {
        flat_top(facets, bottom, Some(area), LEANS.start, LEANING)?;
        // Only the rule for the land reads which side is outside: a pick beside
        // the land (the edges of the engraving) carves with any winding.
        return tells_outside(facets, bodies, bottom, &land, z);
    }
    // The picks can enclose more than the holes of this part: a letter of a
    // different part, or the ground beside this one. Only a hole has walls of
    // an engraving.
    let filled = filled(&land)?;
    flat_top(facets, bottom, Some(&area.intersect(&filled)?), WALL, LEANING_FLOOR)?;
    flat_top(facets, bottom, Some(&area.difference(&filled)?), LEANS.start, LEANING)
}

/// The height of the highest flat face in `area` that is over `bottom` and
/// under `z`. Which side of the face is outside is not read.
fn highest_floor(facets: &[Triangle], area: &Region, bottom: Option<f64>, z: f64) -> Result<Option<f64>, GenError> {
    let mut highest: Option<f64> = None;
    for t in facets {
        let n = (t.b - t.a).cross(t.c - t.a);
        let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
        let at = t.a.z.max(t.b.z).max(t.c.z);
        let cut = at < z - UNDER && bottom.is_none_or(|b| at > b + TOUCH);
        let flat = len > 0.0 && n.z.abs() >= LEANS.end * len;
        if flat && cut && highest.is_none_or(|h| at > h) && meets(t, area)? {
            highest = Some(at);
        }
    }
    Ok(highest)
}

/// `r` with its holes filled.
fn filled(r: &Region) -> Result<Region, GenError> {
    Ok(Region::union_all(r.loops().iter().filter(|l| l.is_ccw()).cloned().collect())?)
}

/// Refuses with `why` a part with a face that leans over `bottom`, inside
/// `picked` where there are picks. `from` is the least share of the normal
/// along Z that counts. Which side of the face is outside is not read: a mesh
/// can be wound the wrong way.
fn flat_top(facets: &[Triangle], bottom: Option<f64>, picked: Option<&Region>, from: f64, why: &str) -> Result<(), GenError> {
    let leans = |t: &&Triangle| {
        let n = (t.b - t.a).cross(t.c - t.a);
        let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
        len > 0.0 && (from..LEANS.end).contains(&(n.z.abs() / len)) && over(t, bottom)
    };
    for t in facets.iter().filter(leans) {
        if picked.map_or(Ok(true), |area| meets(t, area))? {
            return Err(GenError::Invalid(why.into()));
        }
    }
    Ok(())
}

/// Whether the XY shadow of `t` meets `area`.
fn meets(t: &Triangle, area: &Region) -> Result<bool, GenError> {
    let Some((lo, hi)) = area.bounds() else { return Ok(false) };
    let (xs, ys) = ([t.a.x, t.b.x, t.c.x], [t.a.y, t.b.y, t.c.y]);
    let apart = |v: [f64; 3], lo: f64, hi: f64| v.iter().all(|x| *x < lo) || v.iter().all(|x| *x > hi);
    if apart(xs, lo.x, hi.x) || apart(ys, lo.y, hi.y) {
        return Ok(false);
    }
    // A shadow with no width on the grid covers nothing.
    let Some(shadow) = Loop::convex_hull(&[t.a, t.b, t.c].map(|p| Point2::new(p.x, p.y)))? else { return Ok(false) };
    Ok(!Region::new(vec![shadow])?.intersect(area)?.is_empty())
}

/// The lowest and the highest corner of `facets`.
fn span(facets: &[Triangle]) -> Option<([f64; 3], [f64; 3])> {
    let b = setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    Some(([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]))
}

/// The stamp term of [`check`] and [`check_picks`]: a V-Carve of the stock, or
/// of a pick on it, reads the parts, so their poses and shapes are its inputs. Each other operation writes nothing.
/// The parts are digested in the order of their hashes: neither the order of
/// the rows nor a new name makes the path stale.
pub(in crate::operation) fn stamp(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut impl Hasher) {
    let reads = match src {
        SrcRef::Stock => true,
        SrcRef::Selection(items) => on_stock(world, setup, items),
        SrcRef::Entity(_) => false,
    };
    if !reads || !matches!(params, OpParams::VCarve { .. }) {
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
