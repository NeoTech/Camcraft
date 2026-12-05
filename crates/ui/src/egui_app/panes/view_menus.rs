//! The View menu's two submenus (#4498): Panels (the panel toggles, the
//! Panel setups window, Reset layout) and Theme (the switcher rows and the
//! colour-vision modes). They show the rows of the ribbon's View and Theme
//! doors and file the same requests and commands; nothing here changes
//! state of its own. Our own code over the doors' rows; no vendor material.

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ColorVision;
use egui::Ui;

use crate::egui_app::layout::{self, ViewRow};
use crate::state::{CommandKind, LayoutRequest, State};

/// The menu text of a row label: a trailing "..." is the one-character "…"
/// of the desktop menu convention, which a row that opens a dialog ends with.
pub(in crate::egui_app) fn dots(label: impl AsRef<str>) -> String {
    let label = label.as_ref();
    match label.strip_suffix("...") {
        Some(stem) => format!("{stem}\u{2026}"),
        None => label.to_owned(),
    }
}

/// View > Panels: one check row for each panel (the viewport is always
/// open), then Panel setups… and Reset layout.
pub(super) fn panels(ui: &mut Ui, state: &mut State) {
    for row in layout::ROWS {
        let label = dots(layout::row_label(row));
        match row {
            ViewRow::Viewport => {
                let mut on = true;
                ui.add_enabled(false, egui::Checkbox::new(&mut on, label))
                    .on_disabled_hover_text("The 3D viewport is always open");
            }
            ViewRow::Panel(p) => {
                let mut on = state.panels_open.get(p);
                if ui.checkbox(&mut on, label).changed() {
                    state.layout_request = Some(LayoutRequest::Toggle(p));
                }
            }
            ViewRow::Setups => {
                ui.separator();
                if ui.button(label).clicked() {
                    state.panel_setups_open = true;
                }
            }
            ViewRow::Reset => {
                if ui.button(label).clicked() {
                    state.layout_request = Some(LayoutRequest::Reset);
                }
            }
            // #853: the language picker lives on the ribbon's View door,
            // not in the View > Panels submenu.
            ViewRow::Language => continue,
        }
    }
}

/// View > Theme: the theme rows (the current one checked), then the
/// colour-vision modes. A pick queues the door's own command.
pub(super) fn theme(ui: &mut Ui, state: &mut State) {
    let current = theme_of(&state.world);
    let vision = color_vision_of(&state.world);
    for (label, cmd) in state.theme_options() {
        let why = if state.browser_build { crate::browser_files::refusal(&cmd, false) } else { None };
        let live = why.is_none();
        let text = dots(&label);
        let resp = match cmd {
            CommandKind::SelectTheme(r) => {
                let same = r == current;
                let mut on = same;
                let resp = ui.add_enabled(live, egui::Checkbox::new(&mut on, text));
                if resp.changed() && !same {
                    state.pending.push_back(CommandKind::SelectTheme(r));
                }
                resp
            }
            other => {
                let resp = ui.add_enabled(live, egui::Button::new(text));
                if resp.clicked() {
                    state.pending.push_back(other);
                }
                resp
            }
        };
        if let Some(why) = why {
            resp.on_disabled_hover_text(why);
        }
    }
    ui.separator();
    ui.weak("Colour vision");
    for mode in ColorVision::ALL {
        let mut on = mode == vision;
        if ui.checkbox(&mut on, mode.label()).changed() && mode != vision {
            state.pending.push_back(CommandKind::SelectColorVision(mode));
        }
    }
}
