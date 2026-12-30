//! Final-depth finishing and spring bands of 2D Contour (#10240).
//! Provenance: our own axial and rough-cover guards; no vendor material.

use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;

use super::contour_finish::{BandKind, ContourFinish, RadialBand};
use super::contour_params::ContourParams;
use super::contour_whole_fence::Planned;
use super::face::GenError;

/// The cutter must reach from the material top to the effective bottom.
/// The rough band must reach the finishing centre, not just its outside edge.
pub(super) fn final_depth_refusal(p: &ContourParams, f: &ContourFinish) -> Option<String> {
    if !f.at_final_depth { return None; }
    let flute = p.links.approach.tool_flute;
    let top = p.raw_stock_top();
    let depth = top - p.bottom_z;
    if flute.is_finite() && flute > 0.0 && depth > flute + 1e-3 {
        return Some(format!("Finish at final depth: cutter flute length {flute:.3} mm is shorter than the full depth {depth:.3} mm from the stock top to Bottom Z; use a longer flute or turn Finish at final depth off"));
    }
    (f.allowance > p.tool_diameter * 0.5 + 1e-6).then(|| format!(
        "Finish at final depth: remaining material of {0:.3} mm exceeds the rough cutter reach (tool radius {1:.3} mm); reduce Finish allowance or turn Finish at final depth off",
        f.allowance, p.tool_diameter * 0.5
    ))
}

/// Keep each ring's own deepest legal level, including its geometry floor.
pub(super) fn final_ring_levels(pl: &mut Planned) {
    for levels in &mut pl.lad.per_ring {
        if let Some(last) = levels.last().copied() { *levels = vec![last]; }
    }
    pl.lad.zs = pl.lad.per_ring.iter().filter_map(|v| v.last().copied()).collect();
    pl.lad.zs.sort_by(|a, b| b.total_cmp(a));
    pl.lad.zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
}

/// The open-run callback gets only a final level, without changing the
/// material-top reading used by entry, leads and rapids.
pub(super) fn open_band_params(p: &ContourParams, band: &RadialBand, f: &ContourFinish) -> ContourParams {
    let mut bp = p.clone();
    if f.at_final_depth && band.kind != BandKind::Rough {
        bp.stepdown = (p.top_z - p.bottom_z).max(p.stepdown);
        if let Some(stock) = bp.links.approach.stock_top
            && stock > bp.top_z
        {
            bp.links.approach.material_top = Some(bp.links.approach.material_top.unwrap_or(stock).max(stock));
            bp.links.approach.stock_top = None;
        }
    }
    bp
}

/// A whole-model outline that the rough band never reached must not start at
/// full depth. Compare ring centres: the rough sweep must cover the finishing
/// centre; the remaining radial allowance is still left for the finish.
pub(super) fn final_cover(planned: &[Planned], rough: &[Planned], r: f64) -> Result<(), GenError> {
    let mut cover = Region::empty();
    for p in rough {
        for (i, l) in p.band.loops.iter().enumerate() {
            if p.lad.ring(i).is_empty() { continue; }
            let ring = Region::new(vec![l.clone()])?;
            cover = cover.union(&super::contour_whole_reach::band_sweep(&ring, r)?)?;
        }
    }
    if cover.is_empty() { return Ok(()); }
    for p in planned {
        for (i, l) in p.band.loops.iter().enumerate() {
            if p.lad.ring(i).is_empty() { continue; }
            let pts = l.points();
            for (k, a) in pts.iter().enumerate() {
                let b = pts[(k + 1) % pts.len()];
                let mid = Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                for q in [*a, mid] {
                    if !cover.contains(q) {
                        let at = Point3::new(q.x, q.y, p.lad.ring(i).last().copied().unwrap_or(0.0));
                        return Err(GenError::invalid_at(format!(
                            "Finish at final depth: remaining material at ({:.3}, {:.3}) was not reached by the rough band; turn Finish at final depth off or change the roughing geometry",
                            q.x, q.y
                        ), at));
                    }
                }
            }
        }
    }
    Ok(())
}
