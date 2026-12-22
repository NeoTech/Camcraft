//! Appearance icon policy in the Settings window (#6646).

use camcraft_app::prefs::IconAppearance;

use super::*;

#[test]
fn appearance_picks_show_at_once_are_kept_on_apply_and_reset() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("look");
    let mut harness = open_on(&dir, Section::Appearance);
    let entries = harness.state().state.history.done_len();
    let revision = harness.state().state.history.revision();
    assert!(entries > 0, "the seeded document has a history entry");
    assert_eq!(
        combo_value(&harness, settings::THEME).as_deref(),
        Some("Dark")
    );
    assert_eq!(
        combo_value(&harness, settings::ICON_APPEARANCE).as_deref(),
        Some("Colour")
    );
    harness
        .get_by_role_and_label(Role::ComboBox, settings::ICON_APPEARANCE)
        .click();
    harness.run();
    harness.get_by_label("Monochrome").click();
    harness.run_steps(2);
    assert_eq!(
        harness.state().state.icon_appearance,
        IconAppearance::Monochrome,
        "shown at once"
    );
    assert_eq!(
        prefs::load(&dir.join(prefs::FILE_NAME)).0.icon_appearance,
        IconAppearance::Colour,
        "held until Apply"
    );
    harness
        .get_by_role_and_label(Role::ComboBox, settings::COLOR_VISION)
        .click();
    harness.run();
    harness.get_by_label(ColorVision::Protan.label()).click();
    harness.run_steps(3);
    assert_eq!(
        color_vision_of(&harness.state().state.session_prefs),
        ColorVision::Protan,
        "shown at once"
    );
    assert_ne!(
        prefs::load(&dir.join(prefs::FILE_NAME)).0.color_vision,
        ColorVision::Protan,
        "held until Apply"
    );
    harness
        .get_by_role_and_label(Role::ComboBox, settings::THEME)
        .click();
    harness.run();
    harness.get_by_label("Light").click();
    harness.run_steps(3);
    let light = ThemeRef::Named("light".into());
    assert_eq!(theme_of(&harness.state().state.session_prefs), light);
    press(&mut harness, settings::APPLY);
    assert_eq!(
        prefs::load(&dir.join(prefs::FILE_NAME)).0.theme,
        light,
        "kept on Apply"
    );
    assert_eq!(
        prefs::load(&dir.join(prefs::FILE_NAME)).0.icon_appearance,
        IconAppearance::Monochrome,
        "the icon appearance is kept on Apply"
    );
    assert_eq!(
        prefs::load(&dir.join(prefs::FILE_NAME)).0.color_vision,
        ColorVision::Protan,
        "Apply also keeps Protan"
    );
    assert_eq!(harness.state().state.history.done_len(), entries);
    assert_eq!(harness.state().state.history.revision(), revision);
    harness.state_mut().state.run(CommandKind::Undo);
    assert_eq!(harness.state().state.history.done_len(), entries - 1);
    assert_ne!(harness.state().state.history.revision(), revision);
    assert_eq!(
        harness.state().state.icon_appearance,
        IconAppearance::Monochrome
    );
    assert!(
        harness.state().state.settings.open,
        "Apply keeps the window open"
    );
    press(&mut harness, settings::RESET);
    press(&mut harness, settings::OK);
    assert!(!window_open(&harness), "OK closes the window");
    assert_eq!(theme_of(&harness.state().state.session_prefs), ThemeRef::Dark);
    assert_eq!(
        color_vision_of(&harness.state().state.session_prefs),
        ColorVision::Off
    );
    let saved = prefs::load(&dir.join(prefs::FILE_NAME)).0;
    assert_eq!(
        (saved.theme, saved.color_vision),
        (ThemeRef::Dark, ColorVision::Off)
    );
    assert_eq!(
        saved.icon_appearance,
        IconAppearance::Colour,
        "page reset restores Colour"
    );
}

#[test]
fn appearance_cancel_restores_the_choice_before_the_window_opened() {
    let _guard = snapshot_guard();
    let _restore = RestoreDark;
    let dir = temp_dir("appearance-cancel");
    let mut harness = open_on(&dir, Section::Appearance);
    harness
        .get_by_role_and_label(Role::ComboBox, settings::ICON_APPEARANCE)
        .click();
    harness.run();
    harness.get_by_label("Monochrome").click();
    harness.run_steps(2);
    assert_eq!(
        harness.state().state.icon_appearance,
        IconAppearance::Monochrome
    );
    press(&mut harness, settings::CANCEL);
    assert_eq!(
        harness.state().state.icon_appearance,
        IconAppearance::Colour
    );
    assert_eq!(
        prefs::load(&dir.join(prefs::FILE_NAME)).0.icon_appearance,
        IconAppearance::Colour
    );
}
