//! #897: the mouth-diameter field of the spot-to-diameter cycle, shown only for that cycle. It writes
//! whole micrometres, the form the cycle choice stores; a new pick states none (zero) and generation
//! and the command refuse the cycle by name until a diameter is stated.
//!
//! Provenance: our own widget over the cycle choice; no vendor material consulted.

use super::*;

pub(super) fn row(ui: &mut Ui, u: Unit, cycle: &mut camcraft_app::drilling::CycleChoice) {
    let camcraft_app::drilling::CycleChoice::SpotTo { mouth_um } = cycle else {
        return;
    };
    let mut mm = f64::from(*mouth_um) / 1000.0;
    prop_row_hint(ui, "Spot diameter", "the diameter of the dimple at the hole's mouth; the point sets the depth", |ui| {
        num(ui, u, &mut mm)
    });
    // A float cast saturates: a negative number or NaN reads as 0, which the command refuses.
    *mouth_um = (mm * 1000.0).round() as u32;
}
