//! #5611: a 2D Contour tab is as thick in the stock as the Tab height
//! says. The contour kernel carries its tabs below `bottom_z +
//! tab_height` (#2579). Where Bottom Z stands under the stock's bottom -
//! a cut through a sheet into a spoil board - that sum took the
//! break-through out of the tab: Bottom Z 1 mm under the stock and a
//! 1.5 mm tab left 0.5 mm of tab in the stock, and nothing said so. A
//! thin tab can break, and the part then moves into the cutter. There
//! the height counts from the stock's bottom, and the path says so.
//!
//! Provenance: the shop practice that a holding tab is measured in the
//! sheet it holds; our own rule. No vendor material consulted.

use crate::units::{self, Unit};

/// Under this the two bottoms are one plane (the document generation
/// tolerance at the stock boundary).
const Z_TOL: f64 = 1e-6;

/// How far `bottom_z` stands under the stock's bottom on a contour that
/// carries tabs: what the kernel's tab height gains, so that a tab's top
/// stands `tab_height` over the stock's bottom. Zero where there are no
/// tabs, where Bottom Z is at or above the stock's bottom, and where the
/// stock's bottom is not known (`None`: no stock, or a tilted frame the
/// stock box does not read in) - there the height counts from Bottom Z,
/// as it always has.
pub(super) fn under(tab_count: u32, tab_height: f64, bottom_z: f64, stock_bottom: Option<f64>) -> f64 {
    let Some(stock_bottom) = stock_bottom else { return 0.0 };
    let gap = stock_bottom - bottom_z;
    if tab_count > 0 && tab_height > 0.0 && gap.is_finite() && gap > Z_TOL { gap } else { 0.0 }
}

/// The note a contour carries where [`under`] raised its tabs: both
/// bottoms and the tab's top, so the operator reads the tab he gets.
pub(super) fn note(under: f64, tab_height: f64, bottom_z: f64, unit: Unit) -> Option<String> {
    (under > 0.0).then(|| {
        let len = |v: f64| format!("{} {}", units::len(v, unit, 3), unit.suffix());
        format!(
            "tabs: Bottom Z is {} under the stock bottom, so the Tab height {} counts from the stock bottom (Z{}): each tab's top is at Z{}",
            len(under),
            len(tab_height),
            units::len(bottom_z + under, unit, 3),
            units::len(bottom_z + under + tab_height, unit, 3)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_gains_the_break_through_only_under_a_known_stock_bottom() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(near(under(4, 1.5, -1.0, Some(0.0)), 1.0), "1 mm under the stock");
        assert!(near(under(4, 1.5, 0.0, Some(0.0)), 0.0), "at the stock's bottom");
        assert!(near(under(4, 1.5, 2.0, Some(0.0)), 0.0), "above the stock's bottom");
        assert!(near(under(0, 1.5, -1.0, Some(0.0)), 0.0), "no tabs");
        assert!(near(under(4, 0.0, -1.0, Some(0.0)), 0.0), "no tab height");
        assert!(near(under(4, 1.5, -1.0, None), 0.0), "no stock, or a tilted frame");
        assert!(near(under(4, 1.5, f64::NAN, Some(0.0)), 0.0), "a Bottom Z that is not a number");
    }

    #[test]
    fn the_note_names_both_bottoms_and_the_tab_top() {
        let n = note(1.0, 1.5, -1.0, Unit::Millimeters).expect("a note under the stock");
        assert!(n.starts_with("tabs: Bottom Z is 1.000 mm under the stock bottom"), "{n}");
        assert!(n.contains("Tab height 1.500 mm") && n.contains("(Z0.000)") && n.ends_with("Z1.500"), "{n}");
        assert_eq!(note(0.0, 1.5, -1.0, Unit::Millimeters), None, "no note where the height counts from Bottom Z");
    }
}
