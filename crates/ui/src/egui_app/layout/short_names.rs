//! The short name of a row whose own name is wider than the label column of a card, so
//! each field of a page starts at the same place. The row paints the short name. The whole
//! name is in the help of the row, and a screen reader, the page search and a refusal use it.
//! Provenance: our own label rule (a noun of at most 16 characters).

use egui::Ui;

/// The whole name and the short one, by the whole name.
const SHORT: &[(&str, &str)] = &[
    ("Angle from cylinder", "Cylinder angle"),
    ("Approach clearance", "Approach"),
    ("Automatic tabs start offset", "Tabs start"),
    ("Axis point (setup frame)", "Axis point"),
    ("Break-through from", "Measured from"),
    ("Condition undersize", "Rated undersize"),
    ("Contour overrides", "Overrides"),
    ("Control point height", "Point height"),
    ("Control point radius", "Point radius"),
    ("Corner dwell time", "Corner dwell"),
    ("Corner under angle", "Corner under"),
    ("Decrement per peck", "Peck decrement"),
    ("Depth below edge", "Below the edge"),
    ("Descent helix pitch", "Descent pitch"),
    ("Electrode undersize", "Undersize"),
    ("Entry plunge feed", "Entry plunge"),
    ("Extend past open edges", "Past open edges"),
    ("Finishing pass depth", "Finish depth"),
    ("Height above material", "Above material"),
    ("Insert nose radius", "Nose radius"),
    ("Inside boundary offset", "Inside offset"),
    ("Keep the cut off the tool's tip", "Off the tip"),
    ("Largest hole to fill (edges)", "Largest hole"),
    ("Lead-out arc radius", "Lead-out radius"),
    ("Max stay-down distance", "Max stay-down"),
    ("Maximum diameter", "Max diameter"),
    ("Minimum corner angle", "Min corner"),
    ("Minimum diameter", "Min diameter"),
    ("Minimum edge angle", "Min edge angle"),
    ("Number of passes", "Passes"),
    ("Optimal load (% of D)", "Optimal load"),
    ("Outside boundary offset", "Outside offset"),
    ("Overlap past the start", "Overlap"),
    ("Pre-positioning feed", "Position feed"),
    ("Ramp / helix / arc feed", "Entry feed"),
    ("Resolved rotation axis", "Resolved axis"),
    ("Retract at chip break", "Chip retract"),
    ("Run-out clearance", "Run-out"),
    ("Shank and holder guard", "Shank guard"),
    ("Shank outside the holder", "Shank outside"),
    ("Stepdown (radial)", "Radial stepdown"),
    ("Tab cut-off condition", "Cut-off"),
    ("Tilt about X (roll)", "Tilt about X"),
    ("Tilt about Y (pitch)", "Tilt about Y"),
    ("Turn about Z (yaw)", "Turn about Z"),
    ("Unreachable edges", "Unreachable"),
    ("Vertical lead-in height", "Lead-in height"),
];

/// The name that the row `label` paints in `ui`: the short one in a card, unless the language
/// of the window has its own word for the whole name.
#[must_use]
pub(super) fn painted<'a>(ui: &Ui, label: &'a str) -> &'a str {
    if !super::in_card(ui) || solidcraft_ui_text::tr_label(label) != label {
        return label;
    }
    SHORT.binary_search_by_key(&label, |(whole, _)| whole).ok().and_then(|i| SHORT.get(i)).map_or(label, |(_, short)| short)
}

/// Every short name with its whole one, for the test of the rule.
#[cfg(test)]
pub(in crate::egui_app) fn all() -> &'static [(&'static str, &'static str)] {
    SHORT
}

/// Where the fields of the rows of a card started in the last pass, for the test of the rule.
#[cfg(test)]
pub(in crate::egui_app) mod probe {
    use std::cell::RefCell;

    type Rows = (u64, Vec<(String, f32)>);

    thread_local! {
        static ROWS: RefCell<Rows> = const { RefCell::new((0, Vec::new())) };
    }

    pub(in crate::egui_app::layout) fn note(ui: &egui::Ui, label: &str, x: f32) {
        if !crate::egui_app::layout::in_card(ui) {
            return;
        }
        let pass = ui.ctx().cumulative_pass_nr();
        ROWS.with_borrow_mut(|(at, rows)| {
            if *at != pass {
                *at = pass;
                rows.clear();
            }
            rows.push((label.to_owned(), x));
        });
    }

    /// The rows of the last pass that drew one.
    pub(in crate::egui_app) fn rows() -> Vec<(String, f32)> {
        ROWS.with_borrow(|(_, rows)| rows.clone())
    }
}
