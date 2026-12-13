//! Appearance rows of the Settings window (#6646).
//! Provenance: CamCraft's own settings UI.

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::schema::ColorVision;
use camcraft_app::view::UiScale;
use egui::{ComboBox, Ui};

use super::layout;
use super::settings_rows::row;
use super::settings_window::{COLOR_VISION, ICON_APPEARANCE, THEME, UI_SCALE, ui_scale_hint_for};
use crate::state::{CommandKind, State};

/// Draw theme, colour vision, icon appearance and UI scale.
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    let theme = theme_of(&state.world);
    let vision = color_vision_of(&state.world);
    let mut chose: Option<CommandKind> = None;
    let mut chose_theme: Option<usize> = None;
    let options = state.theme_options();
    let selected = state.theme_selection_text();
    let help = "The colours of the whole application.";
    row(ui, THEME, Some(help), |ui| {
        layout::prop_row_hint(ui, THEME, help, |ui| {
            let response = ComboBox::from_id_salt("settings-theme")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for (index, (label, command)) in options.iter().enumerate() {
                        let current =
                            matches!(command, CommandKind::SelectTheme(value) if *value == theme);
                        let why = if state.browser_build {
                            crate::browser_files::refusal(command, false)
                        } else {
                            None
                        };
                        let response = ui.add_enabled(
                            why.is_none(),
                            egui::Button::selectable(current, label.as_str()),
                        );
                        let response = match why {
                            Some(why) => response.on_disabled_hover_text(why),
                            None => response,
                        };
                        if response.clicked() && !current {
                            chose_theme = Some(index);
                        }
                    }
                });
            layout::name_by_row(ui, response.response);
        });
    });
    let help = "Remap the colours for a colour-vision deficiency.";
    row(ui, COLOR_VISION, Some(help), |ui| {
        layout::prop_row_hint(ui, COLOR_VISION, help, |ui| {
            let response = ComboBox::from_id_salt("settings-vision")
                .selected_text(vision.label())
                .show_ui(ui, |ui| {
                    for mode in ColorVision::ALL {
                        if ui.selectable_label(mode == vision, mode.label()).clicked()
                            && mode != vision
                        {
                            chose = Some(CommandKind::SelectColorVision(mode));
                        }
                    }
                });
            layout::name_by_row(ui, response.response);
        });
    });
    let appearance = state.icon_appearance;
    let mut icon_appearance = None;
    let help = "Show CamCraft's icons in role colour or monochrome.";
    row(ui, ICON_APPEARANCE, Some(help), |ui| {
        layout::prop_row_hint(ui, ICON_APPEARANCE, help, |ui| {
            let response = ComboBox::from_id_salt("settings-icon-appearance")
                .selected_text(appearance.label())
                .show_ui(ui, |ui| {
                    for mode in camcraft_app::prefs::IconAppearance::ALL {
                        if ui
                            .selectable_label(mode == appearance, mode.label())
                            .clicked()
                            && mode != appearance
                        {
                            icon_appearance = Some(mode);
                        }
                    }
                });
            layout::name_by_row(ui, response.response);
        });
    });
    ui_scale_row(ui, state);
    if let Some((_, command)) = chose_theme.and_then(|index| options.into_iter().nth(index)) {
        state.settings_pick(command);
    }
    if let Some(command) = chose {
        state.settings_pick(command);
    }
    if let Some(appearance) = icon_appearance {
        state.set_icon_appearance(appearance);
    }
}

pub(super) fn defaults(state: &mut State) {
    let defaults = camcraft_app::prefs::ViewPrefs::default();
    if theme_of(&state.world) != defaults.theme {
        state.settings_pick(CommandKind::SelectTheme(defaults.theme));
    }
    if color_vision_of(&state.world) != defaults.color_vision {
        state.settings_pick(CommandKind::SelectColorVision(defaults.color_vision));
    }
    state.set_icon_appearance(defaults.icon_appearance);
    if state.ui_scale != UiScale::default() {
        state.select_ui_scale(UiScale::default());
    }
}

fn ui_scale_hint() -> &'static str {
    static HINT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HINT.get_or_init(|| ui_scale_hint_for(cfg!(target_os = "macos")))
}

fn ui_scale_row(ui: &mut Ui, state: &mut State) {
    let mut chose = None;
    let hint = ui_scale_hint();
    row(ui, UI_SCALE, Some(hint), |ui| {
        layout::prop_row_hint(ui, UI_SCALE, hint, |ui| {
            let response = ComboBox::from_id_salt("settings-ui-scale")
                .selected_text(state.ui_scale.word())
                .show_ui(ui, |ui| {
                    for scale in UiScale::ALL {
                        if ui
                            .selectable_label(scale == state.ui_scale, scale.word())
                            .clicked()
                            && scale != state.ui_scale
                        {
                            chose = Some(scale);
                        }
                    }
                });
            layout::name_by_row(ui, response.response);
        });
    });
    if let Some(scale) = chose {
        state.select_ui_scale(scale);
    }
}
