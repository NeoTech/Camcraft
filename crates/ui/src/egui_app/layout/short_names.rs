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
    ("Clamp / screw clearance", "Clamp clearance"),
    ("Condition undersize", "Rated undersize"),
    ("Contour overrides", "Overrides"),
    ("Control point height", "Point height"),
    ("Control point radius", "Point radius"),
    ("Corner dwell time", "Dwell time"),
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
    ("Through-cut allowance into spoilboard", "Into spoilboard"),
    ("Tilt about X (roll)", "Tilt about X"),
    ("Tilt about Y (pitch)", "Tilt about Y"),
    ("Turn about Z (yaw)", "Turn about Z"),
    ("Unreachable edges", "Unreachable"),
    ("Vertical lead-in height", "Lead-in height"),
    ("Workholding max rpm", "Max rpm"),
];

/// The name that the row `label` paints in `ui`: the short one in a card, unless the language
/// of the window has its own word for the whole name.
#[must_use]
pub(super) fn painted<'a>(ui: &Ui, label: &'a str) -> &'a str {
    if !super::in_card(ui) || solidcraft_ui_text::tr_label(label) != label {
        return label;
    }
    let short = SHORT.binary_search_by_key(&label, |(whole, _)| whole).ok().and_then(|i| SHORT.get(i)).map_or(label, |(_, short)| short);
    #[cfg(test)]
    probe::form(ui, label, short);
    short
}

/// Every short name with its whole one, for the test of the rule.
#[cfg(test)]
pub(in crate::egui_app) fn all() -> &'static [(&'static str, &'static str)] {
    SHORT
}

/// What the rows of the cards drew in the last pass, for the tests of the page law.
#[cfg(test)]
pub(in crate::egui_app) mod probe {
    use std::cell::RefCell;

    use egui::{Rect, Ui};

    /// One row: its whole name, the place of its controls, and whether its label has a help.
    #[derive(Clone, Debug)]
    pub(in crate::egui_app) struct Row {
        pub label: String,
        pub control: Rect,
        pub help: bool,
    }

    /// The rows of one pass, and the shared fields that were drawn in it.
    #[derive(Clone, Debug, Default)]
    pub(in crate::egui_app) struct Drawn {
        pass: u64,
        pub rows: Vec<Row>,
        pub fields: Vec<Rect>,
        /// Each text that may have a short form: the whole one, and what stands on the page.
        pub forms: Vec<(String, String)>,
        /// The names that two rows of one place have.
        pub twice: Vec<String>,
        /// The identities that rows gave out, each with the row that it is of.
        pub ids: Vec<(egui::Id, egui::Id)>,
    }

    thread_local! {
        static DRAWN: RefCell<Drawn> = RefCell::default();
    }

    fn with(ui: &Ui, note: impl FnOnce(&mut Drawn)) {
        if crate::egui_app::layout::in_card(ui) {
            in_pass(ui, note);
        }
    }

    fn in_pass(ui: &Ui, note: impl FnOnce(&mut Drawn)) {
        let pass = ui.ctx().cumulative_pass_nr();
        DRAWN.with_borrow_mut(|d| {
            if d.pass != pass {
                *d = Drawn { pass, ..Drawn::default() };
            }
            note(d);
        });
    }

    /// [`form`] for the header of a group, which stands over its card.
    pub(in crate::egui_app) fn header(ui: &Ui, whole: &str, shown: &str) {
        in_pass(ui, |d| d.forms.push((whole.to_owned(), shown.to_owned())));
    }

    pub(in crate::egui_app::layout) fn row(ui: &Ui, label: &str, control: Rect, help: bool) {
        with(ui, |d| d.rows.push(Row { label: label.to_owned(), control, help }));
    }

    /// The row that was drawn last has its words beside its box.
    pub(in crate::egui_app::layout) fn words(ui: &Ui, label: &str, help: bool) {
        with(ui, |d| {
            if let Some(r) = d.rows.last_mut() {
                label.clone_into(&mut r.label);
                r.help |= help;
            }
        });
    }

    /// The shared number, list or text field was drawn at `at`.
    pub(in crate::egui_app) fn field(ui: &Ui, at: Rect) {
        with(ui, |d| d.fields.push(at));
    }

    /// The row `of` gave `id` to its controls.
    pub(in crate::egui_app::layout) fn id(ui: &Ui, id: egui::Id, of: egui::Id) {
        with(ui, |d| d.ids.push((id, of)));
    }

    /// A second row `name` was drawn in one place.
    pub(in crate::egui_app::layout) fn twice(ui: &Ui, name: &str) {
        with(ui, |d| d.twice.push(name.to_owned()));
    }

    /// `whole` stands on the page as `shown`.
    pub(in crate::egui_app) fn form(ui: &Ui, whole: &str, shown: &str) {
        with(ui, |d| d.forms.push((whole.to_owned(), shown.to_owned())));
    }

    /// What the last pass with a card drew.
    pub(in crate::egui_app) fn drawn() -> Drawn {
        DRAWN.with_borrow(Clone::clone)
    }
}
