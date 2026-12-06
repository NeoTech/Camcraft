//! The interface fonts (#853): English keeps egui's own set, a translated
//! interface swaps in a face that carries its script.
//!
//! Provenance: our own font wiring over egui's `FontDefinitions` (the
//! vendored egui 0.36 docs); the font itself is Noto Sans SC, SIL OFL 1.1,
//! licence beside it in `assets/ui/fonts/OFL.txt`.
//!
//! The law this module keeps: **a language that cannot draw its own words is
//! not supported**. The source language therefore installs nothing, so the
//! English window is byte-identical to before this module existed (and every
//! existing screenshot test still passes). A translation installs its font
//! first in `Proportional`, so Latin, digits and hanzi inside one label share
//! one face and one line height - the mixed-face baseline jump is the one
//! thing that would look like "the layout broke".
//!
//! Two more laws from the #4259 quick pass:
//! - **The font follows the language in force, never the picked row.** A
//!   `CAMCRAFT_LANG` override refuses a pick, so painting the picked face would
//!   drop the CJK font while the override still asks for Chinese. [`sync`]
//!   reads `camcraft_i18n::lang()` - the one truth - on the frame edge.
//! - **Keep the kit's weight families.** Definitions are built from
//!   `solidcraft_look::fonts::definitions()`, which binds the four Plex weight
//!   families and the symbol fallback. A bare `FontDefinitions::default()`
//!   would strip them and force `Engine::paint` to skip a frame re-binding.

use egui::{Context, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// The bundled Simplified Chinese face's name in `FontDefinitions`.
pub const SC: &str = "noto-sans-sc";

/// Noto Sans SC, pinned to Regular 400 and cut to GB2312 plus punctuation by
/// `scripts/fonts/subset_sc.py` (8 090 code points, 2.3 MB).
const SC_BYTES: &[u8] = include_bytes!("../../../../assets/ui/fonts/NotoSansSC-Regular-Subset.ttf");

/// The bundled face, for the tests that prove it covers the catalogue.
#[cfg(test)]
#[must_use]
pub fn sc_bytes() -> &'static [u8] {
    SC_BYTES
}

/// The context's installed font state: the language whose face is bound and
/// whether a custom face is currently installed. A per-context `Id` avoids a
/// process global (each window owns its `Context`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Installed {
    lang: camcraft_i18n::Lang,
    custom: bool,
}

fn id() -> egui::Id {
    egui::Id::unique("camcraft.fonts.installed")
}

/// The definitions a host with our faces starts from: SolidCraft's Plex
/// weights + symbol fallback, not egui's bare defaults. Kept in one place so
/// `install_for` and the tests agree on what "keep the weight families" means.
fn base_definitions() -> FontDefinitions {
    solidcraft_look::fonts::definitions()
}

#[cfg(test)]
#[must_use]
pub fn test_base_definitions() -> FontDefinitions {
    base_definitions()
}

/// Install the fonts of the language in force, once per context. Kept for the
/// shell startup path; [`sync`] is the frame-edge entry that also follows a
/// language pick.
pub fn install(ctx: &Context) {
    if ctx.data(|d| d.get_temp::<Installed>(id())).is_none() {
        sync(ctx);
    }
}

/// Bring the context's fonts in line with `camcraft_i18n::lang()` - the single
/// truth after a startup read, a live pick or a refused `CAMCRAFT_LANG` pick.
/// A no-op while the language is unchanged, so the four weight families bound
/// by `theme::apply` stay bound across ordinary frames.
pub fn sync(ctx: &Context) {
    let lang = camcraft_i18n::lang();
    let want_custom = !lang.is_source();
    if let Some(state) = ctx.data(|d| d.get_temp::<Installed>(id()))
        && state.lang == lang
        && state.custom == want_custom
    {
        return;
    }
    install_for(ctx, lang);
}

/// Install the fonts of `lang`: nothing for the source language (the shell's
/// `theme::apply` already bound its faces - re-setting defaults here would
/// strip the weight families), the bundled face for a translation that ships
/// one. The picked face is added on top of the kit's definitions so the
/// medium/semibold/bold families keep pointing at real faces.
pub fn install_for(ctx: &Context, lang: camcraft_i18n::Lang) {
    if lang.is_source() {
        // Do not call set_fonts: theme::apply owns the English face set, and
        // replacing it with defaults here would blank the kit's weighted text
        // until the next frame rebinds it.
        ctx.data_mut(|d| d.insert_temp(id(), Installed { lang, custom: false }));
        return;
    }
    let mut defs = base_definitions();
    defs.font_data
        .insert(SC.to_owned(), Arc::new(FontData::from_static(SC_BYTES)));
    // Proportional: first, so a label mixes no two faces.
    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, SC.to_owned());
    // Monospace: last, so the code-font columns keep Hack's metrics and a
    // hanzi that reaches them still has a glyph instead of a box.
    defs.families
        .entry(FontFamily::Monospace)
        .or_default()
        .push(SC.to_owned());
    ctx.set_fonts(defs);
    ctx.data_mut(|d| d.insert_temp(id(), Installed { lang, custom: true }));
}

#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
