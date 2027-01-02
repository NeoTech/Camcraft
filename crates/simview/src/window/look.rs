//! The look of the window (#9456): SolidCraft's dark and light palettes and
//! its interface fonts, which are also the look of CamCraft.
//! Provenance: our own glue over the public API of `solidcraft-theme` and
//! `solidcraft-look`; the licence record is `RECOMMENDED.md`, #655.

use egui::{Color32, Context, FontId, TextStyle, Theme, ThemePreference, Visuals};
use solidcraft_theme::Tokens;

use crate::check::report::Kind;

/// Give `ctx` the look, for the dark and for the light theme. The window
/// then follows the theme of the system, dark when the system names none.
pub fn install(ctx: &Context) {
    for dark in [false, true] {
        // Both calls style the active theme only, so each theme gets its turn.
        solidcraft_theme::set_dark(dark);
        solidcraft_theme::apply(ctx);
        solidcraft_look::fonts::install(ctx);
    }
    // Each theme takes the sizes of its own palette.
    for (theme, t) in [(Theme::Light, Tokens::light()), (Theme::Dark, Tokens::dark())] {
        ctx.style_mut_of(theme, |style| {
            for (name, font) in [
                (TextStyle::Body, FontId::proportional(t.font_body)),
                (TextStyle::Button, FontId::proportional(t.font_body)),
                (TextStyle::Small, FontId::proportional(t.font_small)),
                (TextStyle::Monospace, FontId::monospace(t.font_body)),
            ] {
                style.text_styles.insert(name, font);
            }
            if let Some(heading) = style.text_styles.get_mut(&TextStyle::Heading) {
                heading.size = t.font_heading;
            }
        });
    }
    // `apply` holds the window on one theme: give it back to the system.
    ctx.set_theme(ThemePreference::System);
}

/// The palette of the theme that `visuals` draws.
fn palette(visuals: &Visuals) -> Tokens {
    if visuals.dark_mode { Tokens::dark() } else { Tokens::light() }
}

/// The colour of a kind. Each reads at 4.5:1 (WCAG 2.x) on the panels and
/// on the fields: the palette's plain warning does not on the light ones.
pub(super) fn ink(visuals: &Visuals, kind: Kind) -> Color32 {
    let t = palette(visuals);
    match kind {
        Kind::Fail => t.form_error,
        Kind::NotJudged => t.surface_ink,
        Kind::Pass => visuals.text_color(),
        Kind::Note => t.text_dim,
    }
}

/// The colour of each text on a selected row.
pub(super) fn on_selection(visuals: &Visuals) -> Color32 {
    palette(visuals).selected_ink
}

/// The ground of the 3D view.
#[must_use]
pub fn view_ground(visuals: &Visuals) -> Color32 {
    palette(visuals).viewport_top
}

/// The top bar: its ground, its text, and the rule between two of its parts.
pub(super) fn bar(visuals: &Visuals) -> (Color32, Color32, Color32) {
    let t = palette(visuals);
    (t.app_bar, t.app_bar_text, t.app_bar_separator)
}

/// The colours of the ribbon besides those of a text and of a selection.
pub(super) struct Ribbon {
    /// The lines of an icon.
    pub icon: Color32,
    /// The ground of a button under the pointer.
    pub hover: Color32,
    /// The rule between two groups.
    pub rule: Color32,
}

pub(super) fn ribbon(visuals: &Visuals) -> Ribbon {
    let t = palette(visuals);
    Ribbon { icon: t.icon, hover: t.hover, rule: t.border }
}

/// The colours of the view cube.
pub(super) struct Cube {
    /// The disc under the cube, and its rim.
    pub ground: Color32,
    pub rim: Color32,
    /// A face, a face under the pointer, an edge, and the name of a face.
    pub face: Color32,
    pub hover: Color32,
    pub edge: Color32,
    pub name: Color32,
}

pub(super) fn cube(visuals: &Visuals) -> Cube {
    let t = palette(visuals);
    Cube { ground: t.overlay, rim: t.border, face: t.navigator_face, hover: t.navigator_hover, edge: t.navigator_border, name: t.navigator_text }
}
