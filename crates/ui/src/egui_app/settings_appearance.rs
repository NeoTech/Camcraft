//! Appearance rows of the Settings window (#6646).
//! Provenance: CamCraft's own settings UI.

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::prefs::IconAppearance;
use camcraft_app::schema::ColorVision;
use camcraft_app::view::UiScale;
use egui::Ui;

use super::super::layout;
use super::super::settings_rows::row;
use super::{COLOR_VISION, DROP_W, ICON_APPEARANCE, REOPEN_LAST_PROJECT, THEME, UI_SCALE, ui_scale_hint_for};
use crate::state::{CommandKind, State};

/// Draw theme, colour vision, icon appearance, UI scale and the reopen check.
/// A theme or colour-vision pick runs the same `SelectTheme` /
/// `SelectColorVision` that the Theme door queues (panes/theme_door.rs), at
/// once (`State::settings_pick`).
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    let theme = theme_of(&state.session_prefs);
    let vision = color_vision_of(&state.session_prefs);
    let mut chose: Option<CommandKind> = None;
    let mut chose_theme: Option<usize> = None;
    let options = state.theme_options();
    let selected = state.theme_selection_text();
    let help = "The colours of the whole application.";
    row(ui, THEME, Some(help), |ui| {
        layout::prop_row_hint(ui, THEME, help, |ui| {
            let r = layout::kit_menu(ui, "settings-theme", &selected, DROP_W, |ui| {
                for (k, (label, cmd)) in options.iter().enumerate() {
                    let current = matches!(cmd, CommandKind::SelectTheme(r) if *r == theme);
                    let why = if state.browser_build { crate::browser_files::refusal(cmd, false) } else { None };
                    let r = ui.add_enabled(why.is_none(), egui::Button::selectable(current, label.as_str()));
                    let r = match why {
                        Some(why) => r.on_disabled_hover_text(why),
                        None => r,
                    };
                    if r.clicked() && !current {
                        chose_theme = Some(k);
                    }
                }
            });
            layout::name_by_row(ui, r);
        });
    });
    let help = "Remap the colours for a colour-vision deficiency.";
    row(ui, COLOR_VISION, Some(help), |ui| {
        layout::prop_row_hint(ui, COLOR_VISION, help, |ui| {
            let rows: Vec<(ColorVision, String, Option<&str>)> =
                ColorVision::ALL.into_iter().map(|m| (m, m.label().to_owned(), None)).collect();
            let mut mode = vision;
            let r = layout::kit_choice(ui, "settings-vision", &mut mode, &rows, DROP_W);
            if mode != vision {
                chose = Some(CommandKind::SelectColorVision(mode));
            }
            layout::name_by_row(ui, r);
        });
    });
    let appearance = state.icon_appearance;
    let mut icon_appearance = None;
    let help = "Show CamCraft's icons in role colour or monochrome.";
    row(ui, ICON_APPEARANCE, Some(help), |ui| {
        layout::prop_row_hint(ui, ICON_APPEARANCE, help, |ui| {
            let rows: Vec<(IconAppearance, String, Option<&str>)> =
                IconAppearance::ALL.into_iter().map(|m| (m, m.label().to_owned(), None)).collect();
            let mut mode = appearance;
            let r = layout::kit_choice(ui, "settings-icon-appearance", &mut mode, &rows, DROP_W);
            if mode != appearance {
                icon_appearance = Some(mode);
            }
            layout::name_by_row(ui, r);
        });
    });
    ui_scale_row(ui, state);
    reopen_last_project_row(ui, state);
    if let Some((_, cmd)) = chose_theme.and_then(|k| options.into_iter().nth(k)) {
        state.settings_pick(cmd);
    }
    if let Some(cmd) = chose {
        state.settings_pick(cmd);
    }
    if let Some(appearance) = icon_appearance {
        state.set_icon_appearance(appearance);
    }
}

/// Restore page defaults on Appearance: the Dark theme, no colour-vision
/// remap, colour icons and a 100 % UI scale.
pub(super) fn defaults(state: &mut State) {
    let d = camcraft_app::prefs::ViewPrefs::default();
    if theme_of(&state.session_prefs) != d.theme {
        state.settings_pick(CommandKind::SelectTheme(d.theme));
    }
    if color_vision_of(&state.session_prefs) != d.color_vision {
        state.settings_pick(CommandKind::SelectColorVision(d.color_vision));
    }
    state.set_icon_appearance(d.icon_appearance);
    if state.ui_scale != UiScale::default() {
        state.select_ui_scale(UiScale::default());
    }
    if !state.reopen_last_project {
        state.reopen_last_project = true;
        state.persist_prefs();
    }
}

fn reopen_last_project_row(ui: &mut Ui, state: &mut State) {
    let mut on = state.reopen_last_project;
    let changed = solidcraft_ui_kit::checkbox(ui, REOPEN_LAST_PROJECT, &mut on)
        .on_hover_text("Reopen the project that was open at the last clean quit when starting without a file")
        .changed();
    if changed {
        state.reopen_last_project = on;
        state.persist_prefs();
    }
}

/// The hint of this platform, built once (the platform never changes).
fn ui_scale_hint() -> &'static str {
    static HINT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HINT.get_or_init(|| ui_scale_hint_for(cfg!(target_os = "macos")))
}

/// #4563: the UI scale. A pick is a per-user view setting (never a
/// command); the shell zooms egui to it (`ui_scale.rs`).
fn ui_scale_row(ui: &mut Ui, state: &mut State) {
    let mut chose = None;
    let hint = ui_scale_hint();
    row(ui, UI_SCALE, Some(hint), |ui| {
        layout::prop_row_hint(ui, UI_SCALE, hint, |ui| {
            let rows: Vec<(UiScale, String, Option<&str>)> =
                UiScale::ALL.into_iter().map(|s| (s, s.word().to_owned(), None)).collect();
            let mut pick = state.ui_scale;
            let r = layout::kit_choice(ui, "settings-ui-scale", &mut pick, &rows, DROP_W);
            if pick != state.ui_scale {
                chose = Some(pick);
            }
            layout::name_by_row(ui, r);
        });
    });
    if let Some(s) = chose {
        state.select_ui_scale(s);
    }
}
