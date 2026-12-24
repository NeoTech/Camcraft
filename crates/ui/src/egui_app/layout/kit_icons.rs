//! The icons that SolidCraft's kit paints inside its own controls (#655,
//! RECOMMENDED.md entries "#655 - ..."): the drop-down chevron (`chevron`) and
//! the closed disclosure chevron (`chevron_right`), and since #5232 the
//! application bar's glyphs (`home`, `settings`, `help`, `bug_report`,
//! `heart`, `close`, and `status_warning` for the confirm prompts, #5958),
//! since #5961 the start page's `new` and `folder`, since #5953 the
//! report card's and the viewport status's (`warning`, `delete`, `copy`,
//! `status_pin`) and since #5952 the Browser row's marks (`eye`,
//! `suppress`, `row_warning`, `error`). The kit resolves them
//! from the icon set that the host installs; with none installed it paints
//! nothing, and a kit drop-down looked like a number field. CamCraft
//! installs a set of its own with only these masters, not SolidCraft's
//! icon artwork.
//! Provenance: the Tabler Icons `chevron-down` / `chevron-right` geometry
//! (MIT, assets/ui/LICENSES.md), drawn through SolidCraft's public kit
//! icon API (used with the maintainers' permission, decision 655). The
//! application bar and Browser glyphs are our own simple strokes on the
//! kit's grid.
//! `icons.rs` lists these masters (`KIT_GLYPHS`)
//! and re-exports the install, so it references every icon of the UI.

use solidcraft_ui_kit::icons::{self, IconData, IconSet};

use crate::egui_app::icons::KIT_GLYPHS;

/// The masters, by the names the kit asks for, on the kit's 64-unit grid
/// (the kit scales a master by `px / 64`). `currentColor` is the kit's
/// `line` role; the kit's ink finish tints it.
const CHEVRON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M16 24L32 40L48 24" fill="none" stroke="currentColor" stroke-width="5" stroke-linejoin="round" stroke-linecap="round"/></svg>"#;
const CHEVRON_RIGHT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M24 16L40 32L24 48" fill="none" stroke="currentColor" stroke-width="5" stroke-linejoin="round" stroke-linecap="round"/></svg>"#;

/// #5232: the application bar's glyphs, our own strokes on the 64 grid.
const HOME: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M10 31L32 12L54 31M17 26L17 52L47 52L47 26M27 52L27 38L37 38L37 52" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const SETTINGS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32 8L32 16M32 48L32 56M8 32L16 32M48 32L56 32M15 15L21 21M43 43L49 49M15 49L21 43M43 21L49 15" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="32" cy="32" r="14" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="32" cy="32" r="5" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const HELP: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="23" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M25 26A7 7 0 1 1 35 32C33 33 32 35 32 37L32 39" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="32" cy="46" r="3" fill="currentColor"/></svg>"#;
const BUG_REPORT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M20 32A12 12 0 0 1 44 32L44 40A12 12 0 0 1 20 40Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M32 30L32 52M20 34L10 34M44 34L54 34M21 46L12 52M43 46L52 52M24 14L28 21M40 14L36 21" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const HEART: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32 52L13 33A13 13 0 0 1 32 17A13 13 0 0 1 51 33Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const STATUS_WARNING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32 10L55 50L9 50Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M32 26L32 38" stroke="currentColor" stroke-width="5" stroke-linecap="round" fill="none"/><circle cx="32" cy="44" r="2.5" fill="currentColor"/></svg>"#;
const CLOSE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M20 20L44 44M44 20L20 44" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;

/// #5952: the Browser row's eye (shown, hidden) and its state marks, our
/// own strokes on the 64 grid.
const EYE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M6 32A30 22 0 0 1 58 32A30 22 0 0 1 6 32Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="32" cy="32" r="8" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const SUPPRESS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M6 32A30 22 0 0 1 58 32A30 22 0 0 1 6 32Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M12 12L52 52" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const ROW_WARNING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32 8L58 54L6 54Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M32 24L32 38" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="32" cy="46" r="3" fill="currentColor"/></svg>"#;
const ERROR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="24" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M22 22L42 42M42 22L22 42" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
/// #5961: the start page's tiles, our own strokes on the 64 grid.
const NEW: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M38 10L16 10L16 54L48 54L48 20ZM38 10L38 20L48 20M32 28L32 44M24 36L40 36" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const FOLDER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M8 18L8 50L56 50L56 24L30 24L24 16L8 16Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;

/// #5953: the glyphs of the kit's report card and viewport status: a warning
/// triangle, a bin, two sheets and a pin, our own strokes on the 64 grid.
const WARNING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32 10L56 52L8 52Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M32 25L32 38" stroke="currentColor" stroke-width="5" stroke-linecap="round" fill="none"/><circle cx="32" cy="45" r="3" fill="currentColor"/></svg>"#;
const DELETE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M12 18L52 18M26 18L26 11L38 11L38 18M17 18L20 54L44 54L47 18M27 28L27 44M37 28L37 44" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const COPY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M22 22L50 22L50 52L22 52Z M14 42L14 12L42 12" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const STATUS_PIN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32 54L32 36M20 36L44 36L40 14L24 14Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
/// Discord service mark copied with the recorded maintainer permission from
/// SolidCraft `crates/look/icons/design/svg/flat/discord.svg` at
/// `f6c96216790db2919f160f531981975550bf5c6c`.
const DISCORD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><title>Discord</title><path d="M41.009 7.743C40.384 8.853 39.822 10.002 39.312 11.176C34.462 10.449 29.522 10.449 24.659 11.176C24.162 10.002 23.587 8.853 22.962 7.743C18.405 8.522 13.964 9.887 9.752 11.815C1.404 24.182 -0.855 36.231 0.268 48.114C5.157 51.726 10.632 54.483 16.465 56.244C17.780 54.483 18.941 52.607 19.937 50.654C18.048 49.952 16.223 49.071 14.474 48.050C14.934 47.718 15.380 47.374 15.814 47.042C26.063 51.866 37.933 51.866 48.195 47.042C48.629 47.399 49.076 47.744 49.535 48.050C47.787 49.084 45.962 49.952 44.060 50.667C45.055 52.619 46.217 54.496 47.532 56.257C53.364 54.496 58.840 51.751 63.729 48.139C65.056 34.355 61.457 22.408 54.219 11.827C50.020 9.900 45.579 8.534 41.022 7.769L41.009 7.743ZM21.366 40.800C18.214 40.800 15.597 37.941 15.597 34.406C15.597 30.870 18.112 27.999 21.354 27.999C24.596 27.999 27.174 30.883 27.123 34.406C27.072 37.929 24.583 40.800 21.366 40.800ZM42.630 40.800C39.465 40.800 36.874 37.941 36.874 34.406C36.874 30.870 39.388 27.999 42.630 27.999C45.872 27.999 48.438 30.883 48.387 34.406C48.336 37.929 45.847 40.800 42.630 40.800Z" fill="currentColor" fill-rule="nonzero"/></svg>"#;
const ASSISTANT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M28 10L34 25L49 31L34 37L28 52L22 37L7 31L22 25Z" stroke="currentColor" stroke-width="4" stroke-linejoin="round" fill="none"/><path d="M48 8L51 16L59 19L51 22L48 30L45 22L37 19L45 16Z" fill="currentColor"/></svg>"#;
const UPDATE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M14 34A18 18 0 1 1 20 47M14 34L14 20M14 34L28 34" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
/// Original CamCraft mark for the document-strip plus.
const PLUS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32 16L32 48M16 32L48 32" stroke="currentColor" stroke-width="5" stroke-linecap="round" fill="none"/></svg>"#;

/// #6570: a search box's glass, and the circling arrow of Refresh, our own
/// strokes on the 64 grid.
const ZOOM: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="27" cy="27" r="16" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M39 39L54 54" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const REFRESH: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M50 24A20 20 0 1 0 52 36" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M51 11L51 25L37 25" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;

/// #6570: the library's star, off (an outline) and on (filled), our own strokes on the 64 grid.
const STAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32.0 10.0L38.5 26.1L55.8 27.3L42.5 38.4L46.7 55.2L32.0 46.0L17.3 55.2L21.5 38.4L8.2 27.3L25.5 26.1Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const STAR_FILLED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M32.0 10.0L38.5 26.1L55.8 27.3L42.5 38.4L46.7 55.2L32.0 46.0L17.3 55.2L21.5 38.4L8.2 27.3L25.5 26.1Z" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="currentColor"/></svg>"#;

/// #7556: the view compass's turn-around button: two arrows round a circle, a half turn. Our own
/// strokes on the 64 grid.
const TURN_AROUND: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M12 30A20 20 0 0 1 52 30M45 23L52 31L59 23M52 36A20 20 0 0 1 12 36M5 41L12 33L19 41" stroke="currentColor" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;

/// CamCraft's kit icon data: one colour role (`line`, the stroke of both
/// masters) and the masters. The role's light and dark values only
/// show where a caller paints without an ink; the kit's controls pass one.
const DATA: IconData = IconData {
    role_names: &["line"],
    role_source_hex: &["#000000"],
    palette: [&[[60, 64, 72]], &[[200, 204, 212]]],
    accent_names: &[],
    accents: &[],
    accent_variants: &[],
    masters: &[
        (KIT_GLYPHS[0], "flat", CHEVRON),
        (KIT_GLYPHS[1], "flat", CHEVRON_RIGHT),
        (KIT_GLYPHS[2], "flat", HOME),
        (KIT_GLYPHS[3], "flat", SETTINGS),
        (KIT_GLYPHS[4], "flat", HELP),
        (KIT_GLYPHS[5], "flat", BUG_REPORT),
        (KIT_GLYPHS[6], "flat", HEART),
        (KIT_GLYPHS[7], "flat", CLOSE),
        (KIT_GLYPHS[8], "flat", STATUS_WARNING),
        (KIT_GLYPHS[9], "flat", EYE),
        (KIT_GLYPHS[10], "flat", SUPPRESS),
        (KIT_GLYPHS[11], "flat", ROW_WARNING),
        (KIT_GLYPHS[12], "flat", ERROR),
        (KIT_GLYPHS[13], "flat", NEW),
        (KIT_GLYPHS[14], "flat", FOLDER),
        (KIT_GLYPHS[15], "flat", WARNING),
        (KIT_GLYPHS[16], "flat", DELETE),
        (KIT_GLYPHS[17], "flat", COPY),
        (KIT_GLYPHS[18], "flat", STATUS_PIN),
        (KIT_GLYPHS[19], "flat", DISCORD),
        (KIT_GLYPHS[20], "flat", ASSISTANT),
        (KIT_GLYPHS[21], "flat", UPDATE),
        (KIT_GLYPHS[22], "flat", ZOOM),
        (KIT_GLYPHS[23], "flat", REFRESH),
        (KIT_GLYPHS[24], "flat", STAR),
        (KIT_GLYPHS[25], "flat", STAR_FILLED),
        (KIT_GLYPHS[26], "flat", PLUS),
        (KIT_GLYPHS[27], "flat", TURN_AROUND),
    ],
    aliases: &[],
    icon_accents: &[],
    danger_accent: "",
};

static KIT_ICONS: IconSet = IconSet::new(DATA);

/// Install the set before the kit paints its first control. The kit's
/// install is process-wide and keeps the first set, so one call covers
/// every window and every test context, and a later call does nothing.
pub(crate) fn ensure_installed() {
    super::kit_text::ensure_installed();
    icons::install(&KIT_ICONS);
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use egui::{Rect, Shape, TextureId, Vec2};
    use solidcraft_ui_kit::icons::Look;

    use super::*;
    use crate::egui_app::test_harness::Harness;

    /// Each master (the chevrons and, since #5232, the application bar's
    /// glyphs) resolves in our set and paints pixels at the size the
    /// kit draws it (an empty role or a wrong grid paints none).
    #[test]
    fn the_kit_chevrons_resolve_and_paint_pixels() {
        ensure_installed();
        // Every master of the set, so a glyph added to `KIT_GLYPHS` is covered.
        for name in KIT_GLYPHS {
            let r = icons::resolve(name);
            assert!(!r.placeholder, "{name} resolves to the placeholder");
            for dark in [false, true] {
                let doc = icons::doc_for(r.master, 16).unwrap_or_else(|| panic!("{name} has no master"));
                let look = Look::themed(dark, r.accent, solidcraft_theme::ColorVision::default());
                let pm = icons::render(doc, look, 16).unwrap_or_else(|| panic!("{name} does not render"));
                let inked = pm.pixels().iter().filter(|p| p.alpha() > 0).count();
                assert!(inked >= 16, "{name} (dark {dark}) paints {inked} pixels of 256");
            }
        }
    }

    #[test]
    fn the_document_tab_plus_glyph_resolves_and_paints() {
        ensure_installed();
        let resolved = icons::resolve("plus");
        assert!(!resolved.placeholder, "plus resolves to a master");
        let document = icons::doc_for(resolved.master, 16).expect("plus has a master");
        let look = Look::themed(
            true,
            resolved.accent,
            solidcraft_theme::ColorVision::default(),
        );
        let pixels = icons::render(document, look, 16).expect("plus renders");
        assert!(
            pixels
                .pixels()
                .iter()
                .filter(|pixel| pixel.alpha() > 0)
                .count()
                >= 16,
            "plus paints visible pixels"
        );
    }

    #[test]
    fn the_discord_glyph_matches_solidcraft_bounds() {
        ensure_installed();
        let resolved = icons::resolve("discord");
        let document = icons::doc_for(resolved.master, 16).expect("discord has a master");
        let look = Look::themed(
            true,
            resolved.accent,
            solidcraft_theme::ColorVision::default(),
        );
        let pixels = icons::render(document, look, 16).expect("discord renders");
        let center = &pixels.pixels()[8 * 16 + 8];
        assert!(
            center.alpha() > 0,
            "the Discord silhouette has a filled centre"
        );
        let mut min = (u32::MAX, u32::MAX);
        let mut max = (0, 0);
        for (index, pixel) in pixels.pixels().iter().enumerate() {
            if pixel.alpha() == 0 {
                continue;
            }
            let x = index as u32 % 16;
            let y = index as u32 / 16;
            min.0 = min.0.min(x);
            min.1 = min.1.min(y);
            max.0 = max.0.max(x);
            max.1 = max.1.max(y);
        }
        let width = max.0 - min.0 + 1;
        let height = max.1 - min.1 + 1;
        assert!(
            width >= 15 && height >= 11,
            "the Discord mark fills the same icon box as SolidCraft: {width}x{height}"
        );
    }

    /// Every textured mesh (not the font atlas) that the frame painted.
    fn icon_meshes<S>(h: &Harness<'_, S>) -> Vec<Rect> {
        fn walk(shape: &Shape, out: &mut Vec<Rect>) {
            match shape {
                Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                Shape::Mesh(m) if m.texture_id != TextureId::default() => out.push(m.calc_bounds()),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for c in &h.output().shapes {
            walk(&c.shape, &mut out);
        }
        out
    }

    /// The user saw "Flood" and "6.0 mm" in the same box: the seam's kit
    /// drop-down had no chevron. It now paints one inside its own rect.
    #[test]
    fn a_seam_drop_down_paints_its_chevron() {
        let field = Arc::new(Mutex::new(Rect::NOTHING));
        let seen = Arc::clone(&field);
        let mut h = Harness::builder().with_size(Vec2::new(300.0, 120.0)).build_ui(move |ui| {
            let mut selected = 1;
            let r = super::super::kit_dropdown(ui, "coolant", &mut selected, &["Off", "Flood", "Mist"], 140.0);
            if let Ok(mut f) = seen.lock() {
                *f = r.rect;
            }
        });
        h.run_steps(2);
        let field = field.lock().map(|f| *f).unwrap_or(Rect::NOTHING);
        assert!(field.is_positive(), "the drop-down was laid out");
        let meshes = icon_meshes(&h);
        assert!(
            meshes.iter().any(|m| field.expand(1.0).contains_rect(*m) && m.center().x > field.center().x),
            "no chevron painted in the right half of the drop-down {field:?}; icon meshes: {meshes:?}"
        );
    }
}
