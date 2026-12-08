//! The "cadmpeg program" row of Settings > Tools and import (#1876): the
//! optional path of the external converter that turns a qualified native
//! CAD file into STEP for an import (`ViewPrefs::cadmpeg_path`, #1873).
//! The text is kept when the field is left (Enter or a click elsewhere),
//! through `State::set_cadmpeg_path`, which refuses a path the converter
//! could not start, by name. An empty field clears the path: an import
//! then searches PATH. The per-user file is the one record; the field's
//! text is view state, read from the file once. Desktop only: a browser
//! cannot start a program.
//!
//! Provenance: our own row, specced from issue #1876; our own wording.
//! No vendor material.

use egui::Ui;

use crate::egui_app::layout;
use crate::state::State;

/// The row's label and the field's accessible name.
pub(crate) const CADMPEG_PATH: &str = "cadmpeg program";

/// The field's hover text.
const HELP: &str = "The full path of the cadmpeg program that converts a native CAD file to STEP for an import. \
Leave it empty to search PATH.";

/// Draw the row, and keep a changed path when the field is left.
pub(crate) fn row(ui: &mut Ui, state: &mut State) {
    let id = egui::Id::unique("settings-cadmpeg-path");
    let held: Option<String> = ui.data_mut(|d| d.get_temp(id));
    let mut text = held.unwrap_or_else(|| state.cadmpeg_path().unwrap_or_default());
    let r = layout::text_row(ui, CADMPEG_PATH, &mut text, "settings-cadmpeg-path", 260.0).on_hover_text(HELP);
    if r.lost_focus() {
        let stored = state.cadmpeg_path().unwrap_or_default();
        if text.trim() != stored {
            state.set_cadmpeg_path(&text);
            // The field shows what the file now states: a refused text
            // goes back to the kept path.
            text = state.cadmpeg_path().unwrap_or_default();
        }
    }
    ui.data_mut(|d| d.insert_temp(id, text));
}
