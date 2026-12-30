//! #9295: the Drill page's "Chip-break retract" row - how far the tool backs off at each chip
//! break of the Peck cycle. While none is stated the control sets it, and the row says so in the
//! field's place, as the plasma page does for a height that the controller sets.
//! The row is drawn for the Peck cycle and for Auto (whose holes may get the Peck cycle), and
//! while a retract is stated, so that it can be cleared. The value edits the page draft; Apply
//! rides the command history, and the command refuses by name a value that makes no chain.
//!
//! Provenance: our own row over the model's record (`camcraft_app::cl::ChipBreak`).

use super::*;
use super::super::layout::{auto_opt, readout};
use camcraft_app::cl::ChipBreak;
use camcraft_app::drilling::CycleChoice;
use camcraft_app::operation::{auto_seed, AutoField, OpType, SeedInputs};

/// The row's label: the words of the refusals, of the fact line and of the guide.
pub(crate) const LABEL: &str = "Chip-break retract";
/// The switch: on, the control sets the hop.
pub(crate) const TOGGLE: &str = "Control";
/// What stands in the field's place while no retract is stated.
pub(crate) const DERIVED: &str = "set by the control";

/// The row's hover text: what each of the two states means for the program.
pub(crate) const TIP: &str = "how far the tool backs off at each chip break of the Peck cycle. Set by the control: the hole is posted as the control's own chip-break cycle. A stated chip-break retract: the hole is posted as plain moves, so every control makes this hop";

/// What a stated retract does to a hole that Auto drills right before a pecked one on the same
/// axis (the generator refuses it there when it has a dwell, and the Issues card then has the
/// reason). A part of the row's hover text, and the hover text of [`MARK`]. With cycle Peck every
/// hole is pecked.
pub(crate) const AXIS_HINT: &str =
    "a hole on the same axis right before a pecked one is posted as plain moves too, which make no dwell: set the dwell to 0, clear the chip-break retract, or drill it in an operation of its own";

/// The short mark in the row while a dwell is stated that such a hole would lose.
pub(crate) const MARK: &str = "\u{26A0}";

pub(super) fn row(ui: &mut Ui, u: Unit, kind: OpType, cycle: &CycleChoice, dwell: f64, chip: &mut ChipBreak) {
    if !matches!(cycle, CycleChoice::Peck | CycleChoice::Auto) && !chip.stated() {
        return;
    }
    let seed = auto_seed(kind, AutoField::ChipBreakRetract, SeedInputs::new());
    let auto = matches!(cycle, CycleChoice::Auto);
    auto_opt(ui, LABEL, TOGGLE, &mut chip.retract, DERIVED, seed, |ui, v| {
        if auto && dwell > 0.0 {
            let ink = super::super::theme::current().warn_ink;
            readout(ui, egui::RichText::new(MARK).color(ink)).on_hover_text(AXIS_HINT);
        }
        num(ui, u, v);
    });
    hint(ui, TIP);
    if chip.stated() && auto {
        hint(ui, AXIS_HINT);
    }
}
