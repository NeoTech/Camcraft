//! Tests of the SolidCraft skin (#659, #5546).

use super::*;

#[test]
fn the_built_in_tables_are_solidcraft_palettes() {
    assert_eq!(Tokens::DARK.accent, ACCENT_DARK);
    assert_eq!(Tokens::LIGHT.accent, ACCENT_LIGHT);
    for (t, sc) in [(Tokens::DARK, Sc::dark()), (Tokens::LIGHT, Sc::light())] {
        assert_eq!(t.ink, sc.panel);
        assert_eq!(t.ink_alt, sc.panel_header);
        assert_eq!(t.text, sc.text);
        assert_eq!(t.border, sc.border);
        assert_eq!(t.field_bg, sc.control_fill);
        assert_eq!(t.selection_bg, sc.accent_soft);
        assert_eq!(t.radius_window, sc.radius_xl);
    }
}

#[test]
fn the_cam_groups_and_the_dense_geometry_stay_camcraft_s() {
    for (t, c) in [(Tokens::DARK, Tokens::CLASSIC_DARK), (Tokens::LIGHT, Tokens::CLASSIC_LIGHT)] {
        assert_eq!(t.tool_ground, c.tool_ground);
        assert_eq!(t.cube_label, c.cube_label);
        assert_eq!(t.overlay_panel, c.overlay_panel);
        assert_eq!(t.control_height, c.control_height);
        assert_eq!(t.row_height, c.row_height);
        // #5500: the ribbon card is revD's, 88 points tall.
        assert_eq!(t.cell_h, REVD_CELL_H);
        assert!((crate::theme::ribbon_h(&t) - 88.0).abs() < f32::EPSILON);
    }
}

#[test]
fn the_app_bar_is_solidcraft_s_on_the_built_ins_only() {
    assert_eq!(app_bar(&Tokens::DARK).fill, Sc::dark().app_bar);
    assert_eq!(app_bar(&Tokens::LIGHT).fill, Sc::light().app_bar);
    let mut file = Tokens::LIGHT;
    file.ink_alt = Color32::from_rgb(240, 240, 240);
    assert_eq!(app_bar(&file).fill, file.ink_alt);
    // Its text reads on its fill in both themes.
    for t in [Tokens::DARK, Tokens::LIGHT] {
        let bar = app_bar(&t);
        assert!(crate::contrast::ratio(bar.text, bar.fill) >= 4.5);
    }
}

#[test]
fn the_built_in_accent_text_reads_at_the_body_tier() {
    // #5546: 12-13 point labels need 4.5:1, so the semibold face is
    // not what carries them.
    for t in [Tokens::DARK, Tokens::LIGHT] {
        let r = crate::contrast::ratio(on_accent(&t), t.accent);
        assert!(r >= crate::contrast::BODY, "text on the accent reads {r:.2}:1");
    }
}

#[test]
fn every_accent_fill_of_the_built_ins_passes() {
    // The Donate pill (`pal.accent`, `on_accent`), the selected tab and
    // the kit's primary button and pill (the published palette) all
    // paint white on the same fill.
    for (t, dark) in [(Tokens::DARK, true), (Tokens::LIGHT, false)] {
        publish(&t);
        let k = Sc::get();
        assert_eq!(k, built_in_palette(dark));
        for fill in [t.accent, k.accent, k.form_primary_fill, k.chip] {
            let r = crate::contrast::ratio(k.on_accent, fill);
            assert!(r >= crate::contrast::BODY, "{r:.2}:1");
        }
        assert_eq!(k.on_accent, on_accent(&t));
    }
    publish(&Tokens::DARK);
}

#[test]
fn a_theme_file_s_own_accent_is_not_overridden() {
    let mut file = Tokens::DARK;
    file.accent = Color32::from_rgb(0x3A, 0x88, 0xEE);
    assert!(!file.is_built_in());
    publish(&file);
    assert_eq!(Sc::get().accent, Color32::from_rgb(0x3A, 0x88, 0xEE));
    assert!(crate::contrast::ratio(on_accent(&file), file.accent) >= crate::contrast::BODY);
    publish(&Tokens::DARK);
}

#[test]
fn accent_text_of_a_theme_file() {
    // A theme file: the better of white and black, the body tier.
    for base in [Tokens::DARK, Tokens::LIGHT] {
        for accent in [(200, 90, 40), (120, 160, 220), (90, 90, 90), (240, 200, 60)] {
            let mut file = base;
            file.accent = Color32::from_rgb(accent.0, accent.1, accent.2);
            let r = crate::contrast::ratio(on_accent(&file), file.accent);
            assert!(r >= crate::contrast::BODY, "{accent:?}: {r:.2}:1");
        }
    }
}

#[test]
fn publish_follows_the_ground() {
    publish(&Tokens::LIGHT);
    assert!(!solidcraft_theme::is_dark());
    assert_eq!(solidcraft_theme::accent(), None);
    assert_eq!(Sc::get().accent, ACCENT_LIGHT);
    let mut file = Tokens::DARK;
    file.accent = Color32::from_rgb(200, 90, 40);
    publish(&file);
    assert!(solidcraft_theme::is_dark());
    assert_eq!(Sc::get().accent, file.accent);
    assert_eq!(Sc::get().form_primary_fill, file.accent);
    publish(&Tokens::DARK);
    assert_eq!(Sc::get().accent, ACCENT_DARK);
}

/// The tokens that each kit control paints with (SolidCraft
/// `checks.rs` `paint_box`, `fields.rs` editor and drop-down,
/// `actions.rs` buttons) carry a theme file's values.
#[test]
fn a_theme_file_s_colours_reach_the_kit_controls() {
    for base in [Tokens::DARK, Tokens::LIGHT] {
        let mut file = base;
        file.field_bg = Color32::from_rgb(0x10, 0x10, 0x10);
        file.field_hover = Color32::from_rgb(0x20, 0x24, 0x28);
        file.text = Color32::from_rgb(0xE8, 0xE0, 0xD0);
        file.text_dim = Color32::from_rgb(0xA0, 0x98, 0x90);
        file.border = Color32::from_rgb(0x70, 0x40, 0x40);
        file.accent = Color32::from_rgb(0x30, 0x90, 0x60);
        file.radius_widget = 1;
        publish(&file);
        let k = Sc::get();
        let stroke = file.visuals().widgets.inactive.bg_stroke;
        // Checkbox: fill, hover fill, border, checked fill and mark.
        assert_eq!(k.control_fill, file.field_bg);
        assert_eq!(k.hover, file.field_hover);
        assert_eq!(k.control_border, stroke.color);
        assert_eq!(k.form_primary_fill, file.accent);
        assert_eq!(k.on_accent, on_accent(&file));
        assert_eq!(k.radius_sm, 1);
        // Number and text field: the editor fill (no bevel) and size.
        assert_eq!(k.input_fill(), file.field_bg);
        assert!(k.borders.bevel.is_none());
        assert_eq!(k.font_label, file.font_label);
        // Drop-down: its ink and its arrow.
        assert_eq!(k.form_ink, file.text);
        assert_eq!(k.text_dim, file.text_dim);
        assert_eq!(k.text, file.text);
        assert_eq!(k.border, file.border);
    }
    publish(&Tokens::DARK);
}

#[test]
fn every_accent_state_that_carries_a_label_passes() {
    // #5546: the kit's primary button fill (`form_primary`, hover state)
    // and every fill of the published palette read at the body tier under
    // the label ink, for both built-ins and for a theme file whose hover
    // is a lift that its label does not clear (the dark hover step).
    let mut files = vec![Tokens::DARK, Tokens::LIGHT];
    for base in [Tokens::DARK, Tokens::LIGHT] {
        let mut f = base;
        f.accent = Color32::from_rgb(0x32, 0x76, 0xCF);
        f.accent_hover = mix(f.accent, Color32::WHITE, 48);
        files.push(f);
    }
    for t in files {
        let k = kit_palette(&t);
        for (name, fill) in [("accent", k.accent), ("form_primary", k.form_primary), ("form_primary_fill", k.form_primary_fill), ("chip", k.chip)] {
            let r = crate::contrast::ratio(k.on_accent, fill);
            assert!(r >= crate::contrast::BODY, "{name} reads {r:.2}:1");
        }
    }
    // The old mapping would have failed: white on the dark lift.
    let lift = mix(ACCENT_DARK, Color32::WHITE, 48);
    assert!(crate::contrast::ratio(Color32::WHITE, lift) < crate::contrast::BODY);
}
