//! Provenance: original rule for #10348 - what the Detect holes filter reads
//! on a counterbored hole, and the refusal when it leaves no hole; plain
//! cylinder geometry, no outside source.

use crate::drilling::{Counterbore, CrossHole, Hole};
use crate::operation::HoleFilter;

/// Does a Bore op keep `h`? A stepped hole is listed by its narrow wall, but
/// a Bore stores its ring (`bore_rings::take_rings`), so the diameter of
/// either one can match. The hole type is that of the hole itself.
pub(super) fn bore_keeps(filter: &HoleFilter, h: &Hole, rings: &[Counterbore], tap_diameters: &[f64]) -> bool {
    if filter.matches(h, tap_diameters) {
        return true;
    }
    let by_type = HoleFilter { min_diameter: None, max_diameter: None, hole_type: filter.hole_type };
    h.stepped
        && by_type.matches(h, tap_diameters)
        && rings.iter().any(|c| super::super::bore_rings::ring_of(h, c) && filter.matches_diameter(2.0 * c.radius))
}

/// The refusal when holes were found in `place` and the filter left none:
/// it names each diameter that the filter read, smallest first. `None` when
/// there was no hole before the filter.
pub(super) fn none_passes(place: &str, axial: &[Hole], rings: &[Counterbore], cross: &[CrossHole]) -> Option<String> {
    let mut diameters: Vec<f64> = axial.iter().map(|h| 2.0 * h.radius).collect();
    diameters.extend(rings.iter().map(|c| 2.0 * c.radius));
    diameters.extend(cross.iter().map(|h| 2.0 * h.radius));
    if diameters.is_empty() {
        return None;
    }
    diameters.sort_by(f64::total_cmp);
    let mut words: Vec<String> = diameters.iter().map(|d| format!("{d:.3} mm")).collect();
    words.dedup();
    Some(format!("holes were found in {place}, but none passes the filter - their diameters: {}", words.join(", ")))
}
