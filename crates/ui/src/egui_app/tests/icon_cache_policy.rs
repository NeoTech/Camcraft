//! Runtime icon appearance, palette and badge policy (#6646).

use super::*;
use crate::egui_app::icons::IconPaint;

#[test]
fn icon_cache_uses_the_user_appearance_but_keeps_forced_monochrome_states() {
    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let colour = IconPaint::choose(true, egui::Color32::WHITE);
    let forced = IconPaint::choose(false, egui::Color32::WHITE);
    let colour_id = icons
        .paint(&ctx, Icon::Stock, 16.0, colour, false)
        .expect("colour asset")
        .texture
        .id();
    let forced_id = icons
        .paint(&ctx, Icon::Stock, 16.0, forced, false)
        .expect("mono asset")
        .texture
        .id();
    assert_ne!(colour_id, forced_id);
    icons.set_appearance(camcraft_app::prefs::IconAppearance::Monochrome);
    let now = icons
        .paint(&ctx, Icon::Stock, 16.0, colour, false)
        .expect("mono fallback")
        .texture
        .id();
    assert_eq!(
        now, forced_id,
        "the user preference switches a normal icon to the mono texture"
    );
}

#[test]
fn icon_cache_keeps_non_pilot_and_missing_colour_assets_on_mono() {
    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let requested_colour = IconPaint::choose(true, egui::Color32::WHITE);
    let forced_mono = IconPaint::choose(false, egui::Color32::WHITE);
    let missing = icons
        .paint(&ctx, Icon::Face, 16.0, requested_colour, false)
        .expect("missing colour fallback");
    let forced = icons
        .paint(&ctx, Icon::Face, 16.0, forced_mono, false)
        .expect("forced Face mono");
    assert_eq!(missing.texture.id(), forced.texture.id());
    assert_eq!(missing.tint, forced.tint);
}

#[test]
fn selected_hidden_and_disabled_states_keep_the_mono_draw_policy() {
    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let colour = IconPaint::choose(true, egui::Color32::WHITE);
    let selected = IconPaint::choose(false, egui::Color32::WHITE);
    let disabled_ink = egui::Color32::from_white_alpha(89);
    let disabled = IconPaint::choose(false, disabled_ink);
    let colour_id = icons
        .paint(&ctx, Icon::Contour, 16.0, colour, false)
        .expect("colour")
        .texture
        .id();
    let selected = icons
        .paint(&ctx, Icon::Contour, 16.0, selected, false)
        .expect("selected mono");
    let disabled = icons
        .paint(&ctx, Icon::Contour, 16.0, disabled, false)
        .expect("disabled mono");
    assert_ne!(colour_id, selected.texture.id());
    assert_eq!(selected.texture.id(), disabled.texture.id());
    assert_eq!(disabled.tint, disabled_ink);
}

#[test]
fn hover_reuses_the_colour_texture_and_keeps_draw_time_tint() {
    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let normal = icons
        .paint(
            &ctx,
            Icon::Contour,
            16.0,
            IconPaint::choose(true, egui::Color32::WHITE),
            false,
        )
        .expect("normal colour");
    let hover_tint = egui::Color32::from_rgb(220, 230, 245);
    let hover = icons
        .paint(
            &ctx,
            Icon::Contour,
            16.0,
            IconPaint::RoleColour {
                fallback: hover_tint,
            },
            false,
        )
        .expect("hover colour");
    assert_eq!(normal.texture.id(), hover.texture.id());
    assert_eq!(
        hover.tint,
        egui::Color32::WHITE,
        "colour pixels are never overwritten by a hover tint"
    );
}

#[test]
fn icon_cache_rebuilds_colour_assets_when_the_theme_palette_changes() {
    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let paint = IconPaint::choose(true, egui::Color32::WHITE);
    let blue = icons
        .paint(&ctx, Icon::Contour, 24.0, paint, false)
        .expect("blue colour asset")
        .texture
        .id();
    let mut green = theme::Tokens::DARK;
    green.accent = egui::Color32::from_rgb(36, 128, 67);
    green.accent_hover = egui::Color32::from_rgb(80, 190, 110);
    icons.set_theme(&green, camcraft_app::schema::ColorVision::Off);
    let recoloured = icons
        .paint(&ctx, Icon::Contour, 24.0, paint, false)
        .expect("green colour asset")
        .texture
        .id();
    assert_ne!(
        blue, recoloured,
        "a theme accent change gets a new colour texture"
    );
}

#[test]
fn icon_cache_rekeys_colour_assets_when_colour_vision_changes_but_keeps_mono() {
    use camcraft_app::schema::ColorVision;

    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let colour = IconPaint::choose(true, egui::Color32::WHITE);
    let off = icons
        .paint(&ctx, Icon::Contour, 24.0, colour, false)
        .expect("Off colour asset")
        .texture
        .id();
    icons.set_theme(&theme::Tokens::DARK, ColorVision::Protan);
    let protan = icons
        .paint(&ctx, Icon::Contour, 24.0, colour, false)
        .expect("Protan colour asset")
        .texture
        .id();
    assert_ne!(off, protan);
    icons.set_appearance(camcraft_app::prefs::IconAppearance::Monochrome);
    let mono = icons
        .paint(&ctx, Icon::Contour, 24.0, colour, false)
        .expect("mono asset")
        .texture
        .id();
    icons.set_theme(&theme::Tokens::DARK, ColorVision::Tritan);
    assert_eq!(
        mono,
        icons
            .paint(&ctx, Icon::Contour, 24.0, colour, false)
            .expect("cached mono asset")
            .texture
            .id()
    );
}

#[test]
fn xtask_badge_geometry_matches_the_ui_constants() {
    let source = include_str!("../../../../../xtask/src/icon_badge_layout.rs");
    for (name, value) in [
        ("ROW_EDGE", crate::egui_app::icons::icon_badge_layout::ROW_EDGE),
        ("BADGE_EDGE", crate::egui_app::icons::icon_badge_layout::BADGE_EDGE),
        (
            "BADGE_START",
            crate::egui_app::icons::icon_badge_layout::BADGE_START,
        ),
    ] {
        assert!(
            source.contains(&format!("const {name}: u32 = {value};")),
            "{name} drifted between xtask and the UI"
        );
    }
    assert!(
        source.contains("BADGE_START as f32 + BADGE_EDGE as f32 / 2.0"),
        "badge centre formula drifted"
    );
}
