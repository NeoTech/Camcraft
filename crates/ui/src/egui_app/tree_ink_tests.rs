//! #506: the browser tree's row ink reads on the ground it is painted on,
//! in both built-in themes and whichever appearance the OS reports.
//! Structural (no pixels, no GPU): the inks `painted::row_inks` hands the
//! tree are measured against the grounds the tree paints on, with the
//! same WCAG floor `contrast::readable` holds the theme table to; and the
//! egui context a theme is applied to carries that table in BOTH of its
//! theme slots, so the panel the tree sits on is the table's own fill.
//! Provenance: our own tests over our own palettes.

use super::contrast;
use super::painted::row_inks;
use super::theme::{self, Tokens};

const THEMES: [(&str, Tokens); 2] = [("dark", Tokens::DARK), ("light", Tokens::LIGHT)];

/// Every ground a tree row can sit on: the panel, the strip, and the
/// row's own hover and selection fills.
fn grounds(t: &Tokens) -> [(&'static str, egui::Color32); 4] {
    [
        ("ink", t.ink),
        ("strip", t.strip_fill()),
        ("field_hover", t.field_hover),
        ("selection_bg", t.selection_bg),
    ]
}

#[test]
fn tree_row_ink_clears_body_contrast_on_every_row_ground() {
    for (name, t) in THEMES {
        for hidden in [false, true] {
            for (ground, bg) in grounds(&t) {
                // Only a selected row sits on the selection fill.
                let selected = ground == "selection_bg";
                let (label, suffix) = row_inks(&t, hidden, selected);
                // #655 contrast rule: the label is body text (4.5:1); the
                // suffix and a hidden row's dimmed label are dim labels (3:1).
                let label_floor = if hidden && !selected { contrast::DIM } else { contrast::BODY };
                for (part, ink, floor) in [("label", label, label_floor), ("suffix", suffix, contrast::DIM)] {
                    let r = contrast::ratio(ink, bg);
                    assert!(
                        r >= floor,
                        "{name}: {part} (hidden={hidden}) {ink:?} on {ground} {bg:?} reads {r:.2}:1"
                    );
                }
            }
        }
        assert_eq!(row_inks(&t, false, false).0, t.text, "{name}: a row label is body text");
    }
}

/// #5498 review: the state column of a selected row sits on `selection_bg`.
/// Its word and glyph take the row's body ink there, for each tone, in both
/// built-in themes, at the body tier (4.5:1). Before the fix the warn ink
/// read 1.46:1 on the light theme.
#[test]
fn state_column_ink_on_a_selected_row_clears_body_contrast() {
    use super::tree_state::{RowState, Tone};
    use super::icons::Icon;
    for (name, t) in THEMES {
        for tone in [Tone::Quiet, Tone::Warn] {
            let st = RowState { word: "stale", glyph: Icon::BadgeStale, tone, hover: String::new() };
            let ink = st.ink(&t, true);
            let r = contrast::ratio(ink, t.selection_bg);
            assert!(r >= contrast::BODY, "{name}: {tone:?} state ink on a selected row reads {r:.2}:1");
            // An unselected row keeps the tone's own ink.
            let own = if tone == Tone::Quiet { t.text_dim } else { t.warn_ink };
            assert_eq!(st.ink(&t, false), own, "{name}: {tone:?} unselected ink");
        }
    }
}

/// #5887: a failed row's word takes the body ink on the selection band, and
/// its glyph keeps the error ink there, which reads at the 3:1 mark tier in
/// both built-in themes (an unselected row wears the error ink on both).
#[test]
fn a_failed_state_glyph_keeps_the_error_ink_on_a_selected_row() {
    use super::tree_state::{RowState, Tone};
    use super::icons::Icon;
    for (name, t) in THEMES {
        let error = super::colorvision::palette(camcraft_app::schema::ColorVision::Off).text_on(t.ink).error;
        let st = RowState { word: "failed", glyph: Icon::BadgeWarning, tone: Tone::Error(error), hover: String::new() };
        assert!(contrast::ratio(st.ink(&t, true), t.selection_bg) >= contrast::BODY, "{name}: the word on a selected row");
        assert_eq!(st.glyph_ink(&t, true), error, "{name}: the glyph keeps the error ink");
        let r = contrast::ratio(error, t.selection_bg);
        assert!(r >= contrast::UI, "{name}: the glyph reads {r:.2}:1 on the selection band");
        assert_eq!(st.ink(&t, false), error, "{name}: unselected word");
    }
}

/// The root cause: egui keeps a dark AND a light style and follows the
/// OS appearance. A light-mode system must not swap the table out from
/// under the painted tree - both slots carry the applied table.
#[test]
fn applied_theme_fills_both_egui_theme_slots() {
    for (name, t) in THEMES {
        let ctx = egui::Context::default();
        theme::apply_to(&ctx, &t);
        for slot in [egui::Theme::Dark, egui::Theme::Light] {
            let v = &ctx.style_of(slot).visuals;
            assert_eq!(v.panel_fill, t.ink, "{name}: {slot:?} slot's panel is the table's ink");
            // #655: SolidCraft's model - windows on the panel ground.
            assert_eq!(v.window_fill, t.ink, "{name}: {slot:?} slot's window is the table's");
            assert_eq!(v.override_text_color, Some(t.text), "{name}: {slot:?} slot's text");
            let (label, _) = row_inks(&t, false, false);
            let r = contrast::ratio(label, v.panel_fill);
            assert!(r >= contrast::BODY, "{name}: {slot:?} slot tree label reads {r:.2}:1");
        }
        // The appearance the OS reports flips the active slot; the panel
        // the tree is drawn on stays the table's.
        for os in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_theme(os);
            assert_eq!(ctx.global_style().visuals.panel_fill, t.ink, "{name}: OS {os:?} kept the table");
        }
    }
}
