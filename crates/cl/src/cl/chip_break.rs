//! The stated numbers of the Peck (chip-break) cycle of one hole (#9295),
//! standing beside the expanded chain: how far the tool backs off at each
//! chip break.
//!
//! Provenance: our own record. The behaviour is the chip-break peck of the
//! public RS-274 vocabulary (G73): LinuxCNC's G-code reference gives the
//! back-off of G73 no word (the control fixes it), and a FANUC-style
//! control takes it from a parameter (general machine-tool handbook
//! practice). So a stated back-off cannot ride a canned word: the hole is
//! posted as the plain moves of its chain. No vendor text, no vendor code.

use crate::geometry::units::{self, Unit};

/// The hop of a chip break that states none (mm): what the chain has shown
/// since the Peck cycle exists, about a millimetre. The control's canned
/// cycle makes its own hop there.
pub const DEFAULT_RETRACT: f64 = 1.0;

/// The Peck cycle's stated numbers, in millimetres. `Default` states none:
/// every older document, whose hole posts as the control's canned cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChipBreak {
    /// How far each chip-break hop goes up. `None`: the control's own
    /// chip-break cycle (the chain shows [`DEFAULT_RETRACT`]). `Some`: the
    /// chain makes exactly this hop and the hole is posted as plain moves.
    pub retract: Option<f64>,
}

impl ChipBreak {
    /// The hop the chain makes.
    #[must_use]
    pub fn hop(&self) -> f64 {
        self.retract.unwrap_or(DEFAULT_RETRACT)
    }

    /// A number is stated: the canned cycle of a control cannot say it, so
    /// the hole is posted as the plain moves of its chain.
    #[must_use]
    pub fn stated(&self) -> bool {
        self.retract.is_some()
    }

    /// Every stated number is finite.
    #[must_use]
    pub fn is_finite(&self) -> bool {
        self.retract.is_none_or(f64::is_finite)
    }

    /// The smallest retract a program of `unit` can hold (mm): one step of
    /// the CL text in a millimetre document, one step of the four posted
    /// decimals in an inch document.
    #[must_use]
    pub fn floor(unit: Unit) -> f64 {
        match unit {
            Unit::Inches => 0.0001 * 25.4,
            Unit::Millimeters => super::deep_peck::MIN_LENGTH,
        }
    }

    /// The by-name refusal of a stated retract that no chain can be made
    /// from, or `None`. One law for the command door (validate early) and
    /// the generator's own door. The value is spelled in the document's
    /// `unit` (#740: stored values stay millimetres).
    #[must_use]
    pub fn refusal_in(&self, unit: Unit) -> Option<String> {
        let v = self.retract?;
        let l = |v: f64, places: usize| shown(v, unit, places, None);
        if !v.is_finite() {
            return Some("chip-break retract: the value must be a finite number".into());
        }
        if v <= 0.0 {
            return Some(format!(
                "chip-break retract {} must be above zero: clear it for the control's own chip-break cycle",
                l(v, 3)
            ));
        }
        let floor = Self::floor(unit);
        if v < floor - 1e-12 {
            return Some(format!(
                "chip-break retract {} is under the posted resolution {}: state at least {}",
                shown(v, unit, 6, Some(floor)),
                l(floor, 3),
                l(floor, 3)
            ));
        }
        None
    }

    /// The by-name refusal of a retract that is not less than the hole's
    /// `travel` from the R plane to its bottom (mm), or `None`: every hop
    /// would end at the R plane, which is the Deep cycle and not a chip break.
    #[must_use]
    pub fn too_long_in(&self, travel: f64, unit: Unit) -> Option<String> {
        let v = self.retract?;
        let l = |v: f64| shown(v, unit, 3, None);
        (v >= travel).then(|| {
            format!(
                "chip-break retract {} is not less than the travel from the R plane to the hole bottom ({}): every hop would go back to the R plane - use cycle Deep, or a shorter retract",
                l(v),
                l(travel)
            )
        })
    }
}

/// A length of a refusal in the document's `unit`, with its suffix: `places`
/// millimetre decimals, more (up to twelve) while the text would read as
/// `limit` although the value is not it (0.0009999 beside 0.001), and powers
/// of ten for a number too long to read (1e300).
fn shown(v: f64, unit: Unit, places: usize, limit: Option<f64>) -> String {
    let in_unit = match unit {
        Unit::Inches => v / 25.4,
        Unit::Millimeters => v,
    };
    if in_unit.abs() >= 1e9 {
        return format!("{in_unit:.3e} {}", unit.suffix());
    }
    let reads = |x: f64, p: usize| units::len(x, unit, p).parse::<f64>().ok();
    let mut p = places;
    while p < 12 && limit.is_some_and(|l| l != v && reads(v, p) == reads(l, p)) {
        p += 1;
    }
    format!("{} {}", units::len(v, unit, p), unit.suffix())
}

/// The CL text word of a stated retract: ` HOP<um>`; nothing when none is
/// stated, so every older dump stays as it was.
pub(super) fn text_word(c: &ChipBreak) -> String {
    c.retract.map_or_else(String::new, |v| format!(" HOP{}", (v / super::text::TEXT_SCALE).round() as i64))
}

/// Read one CL text word into `slot` (`v` in millimetres). `false` when
/// `key` is not a word of the chip break.
pub(super) fn read_text_word(slot: &mut ChipBreak, key: &str, v: f64) -> bool {
    if key != "HOP" {
        return false;
    }
    slot.retract = Some(v);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_stated_is_the_old_hop_and_refuses_nothing() {
        let c = ChipBreak::default();
        assert_eq!((c.hop(), c.stated(), c.refusal_in(Unit::Millimeters), c.too_long_in(0.1, Unit::Millimeters)), (1.0, false, None, None));
        assert_eq!(text_word(&c), "");
    }

    #[test]
    fn zero_negative_non_finite_and_under_the_resolution_are_refused_by_name() {
        let r = |v: f64, u: Unit| ChipBreak { retract: Some(v) }.refusal_in(u).unwrap_or_default();
        assert!(r(0.0, Unit::Millimeters).contains("must be above zero"), "{}", r(0.0, Unit::Millimeters));
        assert!(r(-0.2, Unit::Millimeters).contains("must be above zero"));
        assert!(r(f64::NAN, Unit::Millimeters).contains("finite"));
        assert!(r(f64::INFINITY, Unit::Millimeters).contains("finite"));
        assert!(r(0.0004, Unit::Millimeters).contains("under the posted resolution 0.001 mm"), "{}", r(0.0004, Unit::Millimeters));
        assert_eq!(r(0.001, Unit::Millimeters), "");
        // Just under the resolution: the value is not printed as the limit it is under.
        assert!(r(0.0009999, Unit::Millimeters).contains("chip-break retract 0.0009999 mm is under the posted resolution 0.001 mm"), "{}", r(0.0009999, Unit::Millimeters));
        assert!(r(0.00253999, Unit::Inches).contains("chip-break retract 0.0000999996 in is under the posted resolution 0.00010 in"), "{}", r(0.00253999, Unit::Inches));
        // A number too long to read is a power of ten.
        assert!(r(-1e300, Unit::Millimeters).contains("chip-break retract -1.000e300 mm must be above zero"), "{}", r(-1e300, Unit::Millimeters));
        // ... and it is one only from 1e9 of the document's unit on: 2e10 mm is 787 million inches.
        assert!(r(-1234.5, Unit::Millimeters).contains("chip-break retract -1234.500 mm must"), "{}", r(-1234.5, Unit::Millimeters));
        assert!(r(-9.9e8, Unit::Millimeters).contains("chip-break retract -990000000.000 mm must"), "{}", r(-9.9e8, Unit::Millimeters));
        assert!(r(-2e10, Unit::Millimeters).contains("chip-break retract -2.000e10 mm must"), "{}", r(-2e10, Unit::Millimeters));
        assert!(r(-2e10, Unit::Inches).contains("chip-break retract -787401574.80315 in must"), "{}", r(-2e10, Unit::Inches));
        assert!(r(-2.54e11, Unit::Inches).contains("chip-break retract -1.000e10 in must"), "{}", r(-2.54e11, Unit::Inches));
        // An inch program holds four decimals: 0.0001 in = 0.00254 mm.
        assert!(r(0.002, Unit::Inches).contains("under the posted resolution 0.00010 in"), "{}", r(0.002, Unit::Inches));
        assert_eq!(r(0.00254, Unit::Inches), "");
        assert_eq!(r(0.2, Unit::Inches), "");
    }

    #[test]
    fn a_retract_of_the_whole_travel_is_refused_in_the_documents_unit() {
        let c = ChipBreak { retract: Some(2.54) };
        assert_eq!(c.too_long_in(2.55, Unit::Millimeters), None);
        let mm = c.too_long_in(2.54, Unit::Millimeters).unwrap_or_default();
        assert!(mm.contains("chip-break retract 2.540 mm is not less than the travel") && mm.contains("cycle Deep"), "{mm}");
        let huge = ChipBreak { retract: Some(1e300) }.too_long_in(14.0, Unit::Millimeters).unwrap_or_default();
        assert!(huge.contains("chip-break retract 1.000e300 mm is not less than") && huge.len() < 260, "{huge}");
        let inch = c.too_long_in(2.0, Unit::Inches).unwrap_or_default();
        assert!(inch.contains("chip-break retract 0.10000 in"), "{inch}");
    }

    #[test]
    fn the_text_word_reads_back() {
        let c = ChipBreak { retract: Some(0.2) };
        assert_eq!(text_word(&c), " HOP200");
        let mut back = ChipBreak::default();
        assert!(read_text_word(&mut back, "HOP", 0.2) && !read_text_word(&mut back, "CBR", 0.5));
        assert_eq!(back, c);
    }
}
