//! Subtract earlier wire cuts from a section's stock and from
//! `part.union(stock)` (#8360, #8510).
//!
//! Each earlier cut's swept kerf (and for a closed cut, every enclosed
//! piece and loose scrap wholly inside the kerf's convex hull) is
//! removed from `s.stock` and from `s.material` (initialized from
//! `part.union(stock)`). Because the subtraction is per-region rather
//! than a single boolean per height, an earlier cut at one X/Y location
//! removes the part only where it actually cut; an untouched body at
//! another location keeps `main`'s material and findings.
//!
//! Provenance: polygon booleans over `geo2d` (clipper2) and the slug
//! law helpers of `super::slug`. Our own code.

use super::passes;
use super::slug::{components, kerf_hull, kerf_of, plate_at};
use super::{kerf, CutSide, WireSection, SLUG_AREA_TOL};
use crate::cl::Toolpath;
use crate::geo2d::Region;

/// One earlier wire cut whose kerf and enclosed slugs are already gone
/// from the plate at heights `z` within `z_span` (#8360).
pub struct PriorCut<'a> {
    pub name: &'a str,
    pub path: &'a Toolpath,
    pub kerf_offset: f64,
    pub skim_offsets: &'a [f64],
    pub side: CutSide,
    pub taper: bool,
    pub z_span: (f64, f64),
}

/// Remove the material cut away by an earlier wire operation `prior`
/// from `stock` at height `z` (#8360): its swept kerf across all
/// passes, and for a closed cut every enclosed piece (and any loose
/// scrap left wholly inside the kerf's convex hull). Returns `stock`
/// unchanged when `z` lies outside `prior.z_span`.
///
/// # Errors
/// An earlier cut whose path, passes, or remaining plate cannot be
/// read, or when `closed_follower` is true and an earlier cut splits a
/// plate piece into more than one separate piece (nothing states which
/// piece remains clamped).
pub fn cut_stock(
    stock: &Region,
    z: f64,
    prior: &PriorCut<'_>,
    closed_follower: bool,
) -> Result<Region, String> {
    if stock.is_empty() || z < prior.z_span.0 - 1e-6 || z > prior.z_span.1 + 1e-6 {
        return Ok(stock.clone());
    }
    if !(prior.kerf_offset.is_finite() && prior.kerf_offset > 0.0) {
        return Err(format!("earlier wire cut '{}' has kerf offset {} (not a positive number)", prior.name, prior.kerf_offset));
    }
    let wire = kerf::polyline(prior.path, prior.taper).map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?;
    let open = matches!(prior.side, CutSide::Open | CutSide::Centre);
    let passes = if open {
        passes::split_open(&wire, prior.kerf_offset, prior.skim_offsets)
    } else {
        passes::split(&wire.pts, prior.kerf_offset, prior.skim_offsets)
    }
    .map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?;
    let kerf = kerf_of(&wire, &passes, z).map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?;
    let hull = if open {
        None
    } else {
        Some(kerf_hull(&kerf).map_err(|why| format!("earlier wire cut '{}' cannot be read: {why}", prior.name))?)
    };
    let mut remaining = Vec::new();
    for piece in components(stock)? {
        if piece.area() <= SLUG_AREA_TOL {
            continue;
        }
        let after = match &hull {
            None => piece.difference(&kerf).map_err(|e| e.to_string())?,
            Some(h) => plate_at(&piece, &kerf, h)?,
        };
        let subs: Vec<Region> = components(&after)?
            .into_iter()
            .filter(|p| p.area() > SLUG_AREA_TOL)
            .collect();
        if subs.len() > 1 && closed_follower {
            return Err(format!(
                "the wire laws cannot judge the remaining stock: earlier {} cut '{}' split the plate into {} separate pieces (none is stated as clamped)",
                prior.side.word(),
                prior.name,
                subs.len()
            ));
        }
        remaining.extend(subs);
    }
    let mut it = remaining.into_iter();
    let Some(mut acc) = it.next() else {
        return Ok(Region::empty());
    };
    for p in it {
        acc = acc.union(&p).map_err(|e| e.to_string())?;
    }
    Ok(acc)
}

/// Apply every earlier wire cut in `priors` to each section's `stock`
/// and to `part.union(stock)` (#8360, #8510). Storing the cut union in
/// `s.material` removes part material only where an earlier cut
/// actually removed it, leaving untouched regions at the same height
/// intact.
///
/// # Errors
/// Any error returned by [`cut_stock`] on `s.stock` or on the union.
pub fn cut_sections(sections: &mut [WireSection], priors: &[PriorCut<'_>], closed_follower: bool) -> Result<(), String> {
    if priors.is_empty() {
        return Ok(());
    }
    for s in sections.iter_mut() {
        let Some(st) = s.stock.as_mut() else { continue };
        let mut mat = s.part.union(st).map_err(|e| e.to_string())?;
        for prior in priors {
            let next_st = cut_stock(st, s.z, prior, closed_follower)?;
            mat = cut_stock(&mat, s.z, prior, false)?;
            *st = next_st;
        }
        s.material = Some(mat);
    }
    Ok(())
}
