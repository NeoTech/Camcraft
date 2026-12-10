//! The one guard of law (c)'s stock-solid acquittal (#4816, #5645 review) - the ray bound of `stock_top_shell` (a closed surface covers every plan point it encloses) read over the band's own column, with the model excess of #864/#904; our own reading, no vendor material consulted.
//!
//! A stock conviction from the corner cap is dropped only when every
//! reach point's band disc stands above the stock solid. That reading
//! is a proof only when all of these hold, and a doubt on any of them
//! keeps the hit:
//!
//! - the solid is one closed, outward shell with finite vertices
//!   (`stock_top_shell::closed_shell`): an open or corrupt mesh reads a
//!   missing facet as air;
//! - the model excess is a finite, non-negative length: the material may
//!   stand that far outside its facets, sideways and upward;
//! - the move has reach points: an empty list proves nothing;
//! - the disc is the band's column - its centre is the tip plus the
//!   column's offset, the same centre the samples were read at - grown
//!   by the band growth and the excess;
//! - the solid's top in that disc, raised by the excess, is at or below
//!   the band's lowest rim.

use super::prior_leave::part_top_in_disc;
use super::sample_batch::Column;
use super::stock_top_shell::closed_shell;
use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// A stock solid that passed the gate, with the excess it is read at.
pub(super) struct SolidCap<'a> {
    solid: &'a [Triangle],
    excess: f64,
}

impl<'a> SolidCap<'a> {
    /// The cap of `solid`, or `None` when the solid or the excess cannot
    /// carry the proof (module doc). One shell walk for each call.
    pub(super) fn of(solid: Option<&'a [Triangle]>, excess: f64) -> Option<Self> {
        let solid = solid?;
        if !(excess.is_finite() && excess >= 0.0) || !closed_shell(solid) {
            return None;
        }
        Some(Self { solid, excess })
    }

    /// Whether the band column `col` stands above the solid at every
    /// reach point `(tip, z)`. A reading that misses the solid is no
    /// proof, and it answers `false`.
    pub(super) fn clears(&self, pts: &[(Point2, f64)], col: &Column, grow: f64) -> bool {
        let rho = col.r_band + grow + self.excess;
        if pts.is_empty() || !rho.is_finite() {
            return false;
        }
        pts.iter().all(|&(p, z)| {
            let h0 = z + col.lo - col.dip;
            h0.is_finite()
                && part_top_in_disc(self.solid, p.x + col.offx, p.y + col.offy, rho)
                    .is_some_and(|top| top + self.excess <= h0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::SolidCap;
    use crate::geo2d::Point2;
    use crate::geometry::{Point3, Triangle};
    use crate::verify::sample_batch::Column;

    /// A closed, outward box.
    fn boxed(lo: Point3, hi: Point3) -> Vec<Triangle> {
        let p = |x: bool, y: bool, z: bool| {
            Point3::new(if x { hi.x } else { lo.x }, if y { hi.y } else { lo.y }, if z { hi.z } else { lo.z })
        };
        let quad = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
        [
            quad(p(false, false, false), p(false, true, false), p(true, true, false), p(true, false, false)),
            quad(p(false, false, true), p(true, false, true), p(true, true, true), p(false, true, true)),
            quad(p(false, false, false), p(true, false, false), p(true, false, true), p(false, false, true)),
            quad(p(false, true, false), p(false, true, true), p(true, true, true), p(true, true, false)),
            quad(p(false, false, false), p(false, false, true), p(false, true, true), p(false, true, false)),
            quad(p(true, false, false), p(true, true, false), p(true, true, true), p(true, false, true)),
        ]
        .concat()
    }

    fn column(offy: f64) -> Column {
        Column { offx: 0.0, offy, r_band: 6.0, lo: 10.0, dip: 0.0 }
    }

    fn stock() -> Vec<Triangle> {
        boxed(Point3::new(-40.0, -40.0, -20.0), Point3::new(40.0, 40.0, 9.5))
    }

    #[test]
    fn a_closed_solid_below_the_rim_clears_and_every_doubt_keeps_the_hit() {
        let solid = stock();
        let pts = [(Point2::new(0.0, 0.0), 0.0)];
        let cap = |e: f64| SolidCap::of(Some(&solid), e);
        assert!(cap(0.0).is_some_and(|c| c.clears(&pts, &column(0.0), 0.0)), "top 9.5 under rim 10");
        // No reach point proves nothing.
        assert!(cap(0.0).is_some_and(|c| !c.clears(&[], &column(0.0), 0.0)));
        // The stock may stand 2 mm above its facets: 11.5 over the rim.
        assert!(cap(2.0).is_some_and(|c| !c.clears(&pts, &column(0.0), 0.0)));
        for bad in [f64::NAN, f64::INFINITY, -1.0] {
            assert!(cap(bad).is_none(), "excess {bad} is no length");
        }
        assert!(SolidCap::of(None, 0.0).is_none());
        // A disc that misses the solid reads nothing, and keeps the hit.
        assert!(cap(0.0).is_some_and(|c| !c.clears(&pts, &column(500.0), 0.0)));
    }

    #[test]
    fn an_open_or_corrupt_solid_is_no_cap() {
        let mut open = stock();
        open.truncate(10);
        assert!(SolidCap::of(Some(&open), 0.0).is_none(), "a missing face");
        let mut nan = stock();
        nan[2].a.z = f64::NAN;
        assert!(SolidCap::of(Some(&nan), 0.0).is_none(), "a NaN vertex");
        assert!(SolidCap::of(Some(&[]), 0.0).is_none(), "no facets");
    }

    /// The disc is the column's, not the tip's. A low solid under the tip
    /// says nothing of a column that stands 25 mm away: the reading
    /// misses, and the hit stays.
    #[test]
    fn the_disc_is_read_at_the_column_centre() {
        let solid = boxed(Point3::new(-10.0, -10.0, -20.0), Point3::new(10.0, 10.0, 9.5));
        let pts = [(Point2::new(0.0, 0.0), 0.0)];
        let cap = SolidCap::of(Some(&solid), 0.0);
        assert!(cap.is_some_and(|c| !c.clears(&pts, &column(-25.0), 0.0)));
    }
}
