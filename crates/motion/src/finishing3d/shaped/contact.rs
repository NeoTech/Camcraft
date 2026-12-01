//! #1531 pilot: where a flat or bull-nose cutter's axis may not go at
//! one tip height.
//!
//! Provenance: the Minkowski sum of a torus corner as a ball swept over
//! a disc is textbook geometry. The split below is our own derivation.
//! No vendor material consulted.
//!
//! ## The law
//!
//! Let `R` be the radius, `c` the corner radius and `T` the tip height.
//! At the height `h` over the tip, the cutter's radius is
//! `(R - c) + sqrt(c^2 - (c - h)^2)` up to `c`, and `R` above that. So:
//!
//! - **The corner** is the lower half of a ball of radius `c` centred
//!   at `T + c`, swept over a disc of radius `R - c`. The ball scan
//!   ([`level_region`]) gives the ball's region. Growing it by `R - c`
//!   gives the corner's.
//! - **The flank** has the full radius, so it is the material over
//!   `T + c` ([`material_above`]), grown by `R`.
//!
//! The union of the two is exact. The scan reads only the surface. If
//! the lower half-ball meets the solid but not its surface, that half
//! is all inside the solid, so its centre is under the flank's region.
//! The ball's upper half is narrower than the flank, which covers it.
//! That is also why facets wholly above `T + c` can be skipped.
//!
//! The cutter never gets narrower going up, and the flank has no top
//! here, so a tip at any height above `T` is clear wherever `T` is. A
//! vertical plunge to the contour is therefore clear of the model. This
//! says nothing about stock, fixtures or the holder.
//!
//! ## The errors
//!
//! - The scan and the round joins use chords inside the true curve. The
//!   pad covers the circle terms: the scan's disc sagitta, the join's
//!   [`ARC_TOL`] and the lattice. The scan also leaves ellipse chords on
//!   shallow edges, and it can miss a vertex that is extreme only
//!   between two scan directions. **The pad is not a proof for those.**
//!   An independent measurement has to check them.
//! - Contact is read [`EVENT_LIFT`] above the stated tip, so a face that
//!   the tip only touches stays out. The overhead section moves up by
//!   1 to 3 times that amount. This can cut up to 3 nm deeper along Z.
//!   On nearly flat ground it can move the contour in XY by far more.
//! - The mesh's own error is separate, and is not in the pad.

use crate::geo2d::Region;
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::machining3d::material_above;

use super::super::params::dirs;
use super::super::scan::level_region;
use super::ShapedTool;

/// The radial growth (mm) of the region that is cut, over the cutter's
/// own size.
pub(crate) const CONTACT_PAD: f64 = 5e-4;

/// The tolerance (mm) for the number of scan directions: the sagitta of
/// a disc of the corner radius is at most half of it.
const SCAN_TOL: f64 = 1e-4;

/// The chord error (mm) of the round joins.
const ARC_TOL: f64 = 2e-4;

/// Contact is read this far (mm) above the tip. It matches the first
/// nudge of the overhead section, so both parts leave out a face at the
/// tip height.
const EVENT_LIFT: f64 = 1e-6;

/// One cutter's scan, shared by all levels.
pub(super) struct Scan {
    tool: ShapedTool,
    dirs: Vec<(f64, f64)>,
}

/// The two regions of one level, before they are grown.
pub(super) struct Parts {
    tool: ShapedTool,
    ball: Region,
    overhead: Region,
}

impl Scan {
    pub(super) fn new(tool: &ShapedTool) -> Self {
        let dirs = if tool.corner > 0.0 { dirs(tool.corner, SCAN_TOL) } else { Vec::new() };
        Self { tool: *tool, dirs }
    }

    pub(super) fn parts(&self, facets: &[Triangle], tip: f64) -> Result<Parts, GenError> {
        let overhead = material_above(facets, tip + self.tool.corner)?;
        Ok(Parts { tool: self.tool, ball: self.ball(facets, tip)?, overhead })
    }

    /// The corner ball's region. It is empty for a flat tool.
    pub(super) fn ball(&self, facets: &[Triangle], tip: f64) -> Result<Region, GenError> {
        let c = self.tool.corner;
        if c <= 0.0 {
            return Ok(Region::empty());
        }
        let cz = tip + c + EVENT_LIFT;
        let near: Vec<Triangle> = facets
            .iter()
            .filter(|f| {
                let low = f.a.z.min(f.b.z).min(f.c.z);
                let high = f.a.z.max(f.b.z).max(f.c.z);
                low <= cz && high >= tip
            })
            .copied()
            .collect();
        level_region(&near, c, cz, &self.dirs)
    }
}

impl Parts {
    /// The region the axis must stay out of, with `pad` added to the
    /// cutter's radius.
    pub(super) fn grown(&self, pad: f64) -> Result<Region, GenError> {
        let corner = grow(&self.ball, self.tool.core() + pad)?;
        let flank = grow(&self.overhead, self.tool.radius() + pad)?;
        if corner.is_empty() {
            return Ok(flank);
        }
        if flank.is_empty() {
            return Ok(corner);
        }
        Ok(corner.union(&flank)?)
    }
}

/// `region` grown by `by`, with round joins.
pub(super) fn grow(region: &Region, by: f64) -> Result<Region, GenError> {
    if region.is_empty() {
        return Ok(Region::empty());
    }
    Ok(region.offset_fine(by, ARC_TOL)?)
}
