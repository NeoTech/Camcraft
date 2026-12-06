//! Tests for the bundled CJK face (#853). The coverage test reads the
//! font's `cmap` format 4 subtable directly. It adds no dependency: the
//! face ships as data, so a missing glyph is a shipped-data defect that
//! must be caught without a font parser in the product.

use super::{SC, install_for, installed_for_test, reapply, test_base_definitions, test_definitions_for};
use camcraft_i18n::Lang;
use egui::{Context, FontFamily};

const CATALOGUE: &str = include_str!("../../../../assets/i18n/zh-CN.toml");

fn u16be(b: &[u8], i: usize) -> u16 {
    let s = b.get(i..i + 2).expect("short u16 in font");
    u16::from_be_bytes([s[0], s[1]])
}

fn u32be(b: &[u8], i: usize) -> u32 {
    let s = b.get(i..i + 4).expect("short u32 in font");
    u32::from_be_bytes([s[0], s[1], s[2], s[3]])
}

fn i16be(b: &[u8], i: usize) -> i16 {
    u16be(b, i) as i16
}

fn cmap4(b: &[u8]) -> usize {
    let tables = u16be(b, 4) as usize;
    for k in 0..tables {
        let r = 12 + 16 * k;
        if b.get(r..r + 4) == Some(b"cmap") {
            let off = u32be(b, r + 8) as usize;
            let subs = u16be(b, off + 2) as usize;
            for s in 0..subs {
                let rec = off + 4 + 8 * s;
                let sub = off + u32be(b, rec + 4) as usize;
                if u16be(b, sub) == 4 {
                    return sub;
                }
            }
            panic!("the bundled face has no cmap format 4 subtable");
        }
    }
    panic!("the bundled face has no cmap table");
}

fn has_glyph(b: &[u8], cp: u32) -> bool {
    if cp > 0xFFFF {
        return false;
    }
    let sub = cmap4(b);
    let segs = u16be(b, sub + 6) as usize / 2;
    let ends = sub + 14;
    let starts = ends + 2 * segs + 2;
    let deltas = starts + 2 * segs;
    let ranges = deltas + 2 * segs;
    for k in 0..segs {
        let end = u16be(b, ends + 2 * k) as u32;
        if cp > end {
            continue;
        }
        let start = u16be(b, starts + 2 * k) as u32;
        if cp < start {
            return false;
        }
        let delta = i16be(b, deltas + 2 * k) as i32;
        let range = u16be(b, ranges + 2 * k) as usize;
        let glyph = if range == 0 {
            (cp as i32).wrapping_add(delta) as u16
        } else {
            let at = ranges + 2 * k + range + 2 * (cp - start) as usize;
            let raw = u16be(b, at);
            if raw == 0 {
                0
            } else {
                (raw as i32).wrapping_add(delta) as u16
            }
        };
        return glyph != 0;
    }
    false
}

#[test]
fn bundled_face_covers_every_non_ascii_catalogue_character() {
    let mut missing = Vec::new();
    for ch in CATALOGUE.chars() {
        if ch.is_ascii() || ch.is_whitespace() {
            continue;
        }
        if !has_glyph(super::sc_bytes(), ch as u32) {
            missing.push(ch);
        }
    }
    missing.sort_unstable();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "the bundled face misses catalogue characters: {missing:?}"
    );
}

#[test]
fn install_for_accepts_both_shipped_languages() {
    let ctx = Context::default();
    install_for(&ctx, Lang::En);
    install_for(&ctx, Lang::ZhCn);
    assert_eq!(SC, "noto-sans-sc");
}

/// #4259: the CJK face is added on top of the kit's definitions, so the
/// medium/semibold/bold families stay bound. A bare `FontDefinitions::default()`
/// here would strip them and make the kit skip a frame rebinding them.
#[test]
fn the_font_base_keeps_the_kit_weight_families() {
    let defs = test_base_definitions();
    for name in ["ui-medium", "ui-semibold", "ui-bold"] {
        assert!(defs.families.contains_key(&FontFamily::Name(name.into())), "weight family {name} is unbound");
    }
    assert!(defs.font_data.contains_key("plex-sans"), "the Plex face is missing");
}

/// #4259: the CJK face is added on top of the base definitions, never in
/// place of them - the weight families and Plex stay bound.
#[test]
fn the_translated_face_is_added_on_top_of_the_base() {
    let base = test_base_definitions();
    let zh = test_definitions_for();
    assert!(!base.font_data.contains_key(SC), "English installs no CJK face");
    assert!(zh.font_data.contains_key(SC), "Chinese installs the CJK face");
    for name in ["ui-medium", "ui-semibold", "ui-bold"] {
        assert!(zh.families.contains_key(&FontFamily::Name(name.into())), "weight family {name} lost");
    }
}

/// Run one egui pass so a `set_fonts` from the last step is applied, then
/// read the context's *live* definitions - pinning the real fonts, not just
/// our own `Installed` bookkeeping.
fn one_pass(ctx: &Context) {
    ctx.run_ui(egui::RawInput::default(), |_| {}).drop_without_applying_deltas();
}

fn live_has_sc(ctx: &Context) -> bool {
    one_pass(ctx);
    ctx.fonts(|f| f.definitions().font_data.contains_key(SC))
}

struct LangGuard((camcraft_i18n::Lang, bool));
impl Drop for LangGuard {
    fn drop(&mut self) {
        camcraft_i18n::restore_for_test(self.0);
    }
}

/// #4259: both broken transitions are pinned against egui's LIVE fonts, not
/// just our bookkeeping. ZhCn -> En must actually drop the bundled face from
/// the context's definitions, and a theme change (which replaces egui's
/// fonts while `Installed` still says ZhCn) must be repaired by `reapply`.
#[test]
fn the_face_follows_the_language_and_survives_a_theme_swap() {
    let _lang = LangGuard(camcraft_i18n::state_for_test());
    let ctx = Context::default();

    camcraft_i18n::set_lang(Lang::ZhCn);
    install_for(&ctx, Lang::ZhCn);
    assert_eq!(installed_for_test(&ctx), Some((Lang::ZhCn, true)));
    assert!(live_has_sc(&ctx), "Chinese installs the CJK face in the live fonts");

    // ZhCn -> En: the base definitions must be reinstalled, removing SC from
    // the context's fonts (not only flipping our `Installed` flag).
    camcraft_i18n::set_lang(Lang::En);
    install_for(&ctx, Lang::En);
    assert_eq!(installed_for_test(&ctx), Some((Lang::En, false)));
    assert!(!live_has_sc(&ctx), "English removes the CJK face from the live fonts");

    // A theme change installs the base faces and removes SC while the live
    // language is still Chinese; `Installed` is untouched, so only `reapply`
    // can bring the face back by reading the language in force.
    camcraft_i18n::set_lang(Lang::ZhCn);
    install_for(&ctx, Lang::ZhCn);
    assert!(live_has_sc(&ctx), "CJK face back before the theme swap");
    crate::egui_app::theme::apply(&ctx);
    assert_eq!(installed_for_test(&ctx), Some((Lang::ZhCn, true)), "theme swap leaves our bookkeeping intact");
    assert!(!live_has_sc(&ctx), "theme::apply dropped SC from the live fonts");
    reapply(&ctx);
    assert_eq!(installed_for_test(&ctx), Some((Lang::ZhCn, true)));
    assert!(live_has_sc(&ctx), "reapply restores SC after a re-theme");
}
