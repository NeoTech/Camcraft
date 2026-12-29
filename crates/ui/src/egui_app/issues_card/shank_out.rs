//! The ways out of a shank that is thicker than its cutter, with the flute
//! length that clears the cut.
//! Provenance: our own shop words; no HSMWorks material involved.

use camcraft_app::units::{self, Unit};

/// `mm` as a length that is never less than it: the last digit goes up.
fn at_least(mm: f64, unit: Unit) -> String {
    let (step, digits) = if unit == Unit::Millimeters { (0.1, 1) } else { (0.254, 2) };
    let up = (mm / step - 1e-6).ceil() * step;
    let text = units::len(up, unit, digits);
    format!("{} {}", text.trim_end_matches('0').trim_end_matches('.'), unit.suffix())
}

/// The ways out where the path cuts `depth` mm deep. A neck helps while the
/// holder stays over the cut (`holder_clear`; measured on both cases, a necked
/// tool posts). Beside the finished `part` a shank not thicker than the cutter
/// helps too; in uncut stock a wider channel does.
pub(in crate::egui_app::issues_card) fn words(depth: f64, part: bool, holder_clear: bool, unit: Unit) -> String {
    let flutes = format!("use a tool with at least {} of flutes", at_least(depth, unit));
    match (part, holder_clear) {
        (true, true) => flutes + ", give the tool a neck, or a shank not thicker than the cutter",
        (true, false) => flutes,
        (false, true) => flutes + ", give the tool a neck, or clear the stock wider first",
        (false, false) => flutes + ", or clear the stock wider first",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_length_is_never_less_than_the_cut() {
        assert_eq!(words(22.0, true, true, Unit::Millimeters), "use a tool with at least 22 mm of flutes, give the tool a neck, or a shank not thicker than the cutter");
        assert_eq!(words(30.0, false, true, Unit::Millimeters), "use a tool with at least 30 mm of flutes, give the tool a neck, or clear the stock wider first");
        assert_eq!(words(30.0, false, false, Unit::Millimeters), "use a tool with at least 30 mm of flutes, or clear the stock wider first", "a holder in the cut: no neck");
        assert_eq!(at_least(20.501, Unit::Millimeters), "20.6 mm");
        assert_eq!(at_least(25.5, Unit::Inches), "1.01 in");
        assert!(!words(60.0, true, false, Unit::Millimeters).contains("shank"), "the holder would be in the cut");
    }
}
