//! #661: the structural pins of the icon tables, split out of
//! structural.rs (which sits at the 400-line law): every operation kind
//! and every tool kind wears its own SVG-mastered glyph, and the tree rows,
//! status badges and actions are SVG-mastered too.
//! Provenance: our own test; no HSMWorks material involved.

use super::*;

/// #661: every operation kind wears its own glyph - an `op-*` PNG drawn
/// from an SVG master in assets/ui/svg/ - and no two kinds share one (the
/// toolbar's Create cells and the tree's op rows tell kinds apart by it).
/// The pixels themselves are pinned against their masters by xtask's
/// `committed_icon_pngs_match_their_svg_masters`.
#[test]
fn every_op_kind_has_its_own_svg_mastered_icon() {
    use std::collections::HashSet;
    let svg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/ui/svg");
    let mut seen = HashSet::new();
    for k in camcraft_app::operation::KindInfo::ALL {
        let icon = crate::egui_app::op_icons::op_icon(k.ty);
        assert!(seen.insert(icon), "{:?} shares {icon:?} with another kind", k.ty);
        let file = icon.file();
        assert!(file.starts_with("op-"), "{:?} wears the stand-in {file}.png", k.ty);
        assert!(svg.join(format!("{file}.svg")).is_file(), "{file}.png has no SVG master");
    }
    // No two slots of the table load the same PNG either.
    let files: HashSet<&str> = Icon::ALL.iter().map(|i| i.file()).collect();
    assert_eq!(files.len(), Icon::ALL.len(), "two icon slots share a PNG");
}

/// Every tool kind the editor can set, read from the editor's own kind
/// numbering (`ToolUi::tool_kind`, exhaustive in `from_tool`) - not a hand
/// list: a kind the numbering gains is enumerated here with it.
pub(super) fn every_tool_kind() -> Vec<camcraft_app::tools::ToolKind> {
    let mut ui = crate::state::ToolUi::default();
    let mut kinds = Vec::new();
    for i in 0..64 {
        ui.kind = i;
        let k = ui.tool_kind();
        if !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    kinds
}

/// #661 section 4: every tool kind wears its own `tool-*` glyph with an SVG
/// master, and no two kinds share one (the tool library rows and the
/// picker tell kinds apart by it).
#[test]
fn every_tool_kind_has_its_own_svg_mastered_icon() {
    use std::collections::HashSet;
    let svg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/ui/svg");
    let kinds = every_tool_kind();
    assert!(kinds.len() >= 13, "the editor numbers {} tool kinds", kinds.len());
    let mut seen = HashSet::new();
    for k in kinds {
        let icon = crate::egui_app::tool_icons::tool_icon(k);
        assert!(seen.insert(icon), "{k:?} shares {icon:?} with another kind");
        let file = icon.file();
        assert!(file.starts_with("tool-"), "{k:?} wears the stand-in {file}.png");
        assert!(svg.join(format!("{file}.svg")).is_file(), "{file}.png has no SVG master");
        // Never an operation's glyph: Drill the tool is not Drill the op.
        assert!(
            camcraft_app::operation::KindInfo::ALL.iter().all(|o| crate::egui_app::op_icons::op_icon(o.ty) != icon),
            "{k:?} wears an operation's glyph"
        );
    }
}

#[test]
fn icon_cache_uses_the_user_appearance_but_keeps_forced_monochrome_states() {
    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let colour = crate::egui_app::icons::IconPaint::choose(true, egui::Color32::WHITE);
    let forced = crate::egui_app::icons::IconPaint::choose(false, egui::Color32::WHITE);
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
    assert_eq!(
        now,
        icons
            .paint(&ctx, Icon::Stock, 16.0, colour, false)
            .expect("cached")
            .texture
            .id()
    );
}

#[test]
fn icon_cache_keeps_non_pilot_icons_on_their_mono_artwork() {
    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let requested_colour = crate::egui_app::icons::IconPaint::choose(true, egui::Color32::WHITE);
    let forced_mono = crate::egui_app::icons::IconPaint::choose(false, egui::Color32::WHITE);
    let colour_request = icons
        .paint(&ctx, Icon::Face, 16.0, requested_colour, false)
        .expect("Face mono fallback")
        .texture
        .id();
    let mono_request = icons
        .paint(&ctx, Icon::Face, 16.0, forced_mono, false)
        .expect("forced Face mono")
        .texture
        .id();
    assert_eq!(colour_request, mono_request);
}

#[test]
fn icon_cache_rebuilds_colour_assets_when_the_theme_palette_changes() {
    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let paint = crate::egui_app::icons::IconPaint::choose(true, egui::Color32::WHITE);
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
    assert_ne!(blue, recoloured, "a theme accent change gets a new colour texture");
    assert_eq!(
        recoloured,
        icons
            .paint(&ctx, Icon::Contour, 24.0, paint, false)
            .expect("cached green asset")
            .texture
            .id(),
        "the same palette remains cached"
    );

    icons.set_appearance(camcraft_app::prefs::IconAppearance::Monochrome);
    let mono = icons
        .paint(&ctx, Icon::Contour, 24.0, paint, false)
        .expect("mono asset")
        .texture
        .id();
    green.accent = egui::Color32::from_rgb(120, 40, 180);
    green.accent_hover = egui::Color32::from_rgb(180, 100, 230);
    icons.set_theme(&green, camcraft_app::schema::ColorVision::Off);
    assert_eq!(
        mono,
        icons
            .paint(&ctx, Icon::Contour, 24.0, paint, false)
            .expect("cached mono asset")
            .texture
            .id(),
        "monochrome rendering does not depend on the accent palette"
    );
}

#[test]
fn icon_cache_rekeys_colour_assets_when_colour_vision_changes_but_keeps_mono() {
    use camcraft_app::schema::ColorVision;

    let ctx = egui::Context::default();
    theme::apply_to(&ctx, &theme::Tokens::DARK);
    let icons = IconSet::load(&ctx);
    let colour = crate::egui_app::icons::IconPaint::choose(true, egui::Color32::WHITE);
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
fn setup_and_browser_preview_enables_exactly_the_selected_twenty_three_assets() {
    use std::collections::BTreeSet;

    let actual = Icon::ALL
        .iter()
        .filter(|icon| icon.supports_colour())
        .map(|icon| icon.file())
        .collect::<BTreeSet<_>>();
    let expected = BTreeSet::from([
        "act-generate",
        "act-post",
        "arrow-back-up",
        "arrow-forward-up",
        "badge-never",
        "badge-ok",
        "badge-stale",
        "badge-warning",
        "device-floppy",
        "file-import",
        "file-plus",
        "folder-open",
        "op-contour",
        "tools",
        "tree-fixture",
        "tree-machine",
        "tree-op-group",
        "tree-part",
        "tree-setup",
        "tree-stock",
        "tree-wcs",
        "view-panels",
        "view-theme",
    ]);
    assert_eq!(actual, expected);
}

#[test]
fn browser_operation_icon_gets_a_nine_pixel_badge_with_eight_pixel_offset() {
    use std::collections::HashMap;

    use solidcraft_ui_kit::browser::BrowserState;

    use crate::egui_app::browser_tree::Leaf;
    use crate::egui_app::{browser_kit, tree_rows};

    let rects = |tokens: theme::Tokens, state: Option<crate::egui_app::tree_state::RowState>| {
        let row = tree_rows::Row {
            label: "Contour1".into(),
            suffix: String::new(),
            kind: tree_rows::Kind::Op,
            icon: Some(Icon::Contour),
            state,
            selected: false,
            hidden: false,
            depth: 1,
        };
        let rows = vec![row];
        let leaves = vec![Leaf::Op("Contour1".into())];
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(300.0, 80.0))
            .build_ui_state(
                move |ui, browser: &mut BrowserState| {
                    theme::apply_to(ui.ctx(), &tokens);
                    let icons = IconSet::load(ui.ctx());
                    let _ = browser_kit::show(ui, browser, &rows, &leaves, &HashMap::new(), Some(&icons));
                },
                BrowserState::default(),
            );
        h.run_steps(2);
        fn walk(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                    out.push(mesh.calc_bounds());
                }
                egui::Shape::Rect(rect) if rect.fill_texture_id() != egui::TextureId::default() => {
                    out.push(rect.rect);
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &h.output().shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    };
    for tokens in [theme::Tokens::DARK, theme::Tokens::LIGHT] {
        let plain = rects(tokens, None);
        assert_eq!(plain.iter().filter(|r| r.width().round() == 16.0).count(), 1);
        assert!(plain.iter().all(|r| r.width().round() != 9.0));

        let stale = crate::egui_app::tree_state::RowState {
            word: "stale",
            tone: crate::egui_app::tree_state::Tone::Warn,
            hover: "2D Contour".into(),
        };
        let with_badge = rects(tokens, Some(stale));
        let parent = *with_badge
            .iter()
            .find(|r| r.width().round() == 16.0)
            .expect("16 px operation icon");
        let badge = *with_badge
            .iter()
            .find(|r| r.width().round() == 9.0)
            .expect("9 px stale badge");
        assert!((badge.left() - parent.left() - 8.0).abs() < 0.15);
        assert!((badge.top() - parent.top() - 8.0).abs() < 0.15);
    }
}

/// The operation page's six section tabs wear their own `sec-*` glyphs,
/// one per tab the page can show, each SVG-mastered - the rule the
/// operation rows follow, applied to the tab bar.
#[test]
fn every_section_tab_has_its_own_svg_mastered_icon() {
    use std::collections::HashSet;
    let svg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/ui/svg");
    let mut seen = HashSet::new();
    for i in 0..crate::egui_app::op_tabs::SECTIONS.len() {
        let icon = crate::egui_app::op_tabs::sec_icon(i);
        assert!(seen.insert(icon), "tab {i} shares an icon with another tab");
        let file = icon.file();
        assert!(file.starts_with("sec-"), "tab {i} wears the stand-in {file}.png");
        assert!(svg.join(format!("{file}.svg")).is_file(), "{file}.png has no SVG master");
    }
}

/// #661 sections 6-8: the tree rows, badges and CamCraft actions are our
/// own SVG-mastered glyphs, no longer the stand-ins they borrowed.
#[test]
fn tree_rows_badges_and_actions_are_svg_mastered() {
    let svg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/ui/svg");
    let ours = [
        (Icon::Setup, "tree-"), (Icon::Model, "tree-"), (Icon::Stock, "tree-"), (Icon::WorkOffset, "tree-"),
        (Icon::Fixture, "tree-"), (Icon::Machine, "tree-"), (Icon::OpGroup, "tree-"),
        (Icon::BadgeNever, "badge-"), (Icon::BadgeOk, "badge-"), (Icon::BadgeStale, "badge-"), (Icon::BadgeWarning, "badge-"),
        (Icon::Generate, "act-"), (Icon::Post, "act-"), (Icon::Simulate, "act-"), (Icon::Toolpaths, "act-"),
        (Icon::EyeOff, "act-"), (Icon::FrameAll, "act-"), (Icon::DebugInfo, "act-"), (Icon::Report, "act-"),
    ];
    for (icon, prefix) in ours {
        let file = icon.file();
        assert!(file.starts_with(prefix), "{icon:?} loads {file}.png, not a {prefix}* glyph");
        assert!(svg.join(format!("{file}.svg")).is_file(), "{file}.png has no SVG master");
    }
}

/// #661 section 7, on the kit row since #5952: the row's mark says what
/// its state word says - a refusal wears the error mark, a stale or review
/// path the warning, a current or never-run path none; no new state.
#[test]
fn status_badge_follows_the_row_status() {
    use crate::egui_app::browser_kit::status_of;
    use crate::egui_app::tree_state::row_tone;
    use crate::operation_state::Word;
    use solidcraft_ui_kit::Status;
    for (word, mark) in [
        (Word::Never, None),
        (Word::UpToDate, None),
        (Word::Stale, Some(Status::Warning)),
        (Word::Review, Some(Status::Warning)),
        (Word::Failed, Some(Status::Error)),
        (Word::PostRefused, Some(Status::Error)),
        (Word::Blocked, Some(Status::Error)),
    ] {
        assert_eq!(status_of(row_tone(word)), mark, "{word:?}");
    }
}
