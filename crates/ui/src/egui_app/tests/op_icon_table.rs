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
fn pilot_enables_the_exact_thirty_asset_issue_scope() {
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
        "op-multiaxis-contour",
        "op-drill",
        "op-finish3d",
        "op-pocket",
        "op-pocket3d",
        "op-swarf",
        "tool-drill",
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
fn original_twelve_icon_pilot_is_inside_the_colour_scope() {
    use std::collections::BTreeSet;

    let colour = Icon::ALL
        .iter()
        .filter(|icon| icon.supports_colour())
        .map(|icon| icon.file())
        .collect::<BTreeSet<_>>();
    for stem in [
        "tool-drill",
        "op-drill",
        "tree-stock",
        "tree-wcs",
        "badge-stale",
        "act-post",
        "op-pocket",
        "op-contour",
        "op-pocket3d",
        "op-finish3d",
        "op-swarf",
        "op-multiaxis-contour",
    ] {
        assert!(colour.contains(stem), "{stem} is missing from the pilot");
    }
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
            badge: Some(Icon::BadgeStale),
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
    for (word, icon) in [
        (Word::Never, Icon::BadgeNever),
        (Word::UpToDate, Icon::BadgeOk),
        (Word::Stale, Icon::BadgeStale),
        (Word::Review, Icon::BadgeWarning),
        (Word::Failed, Icon::BadgeWarning),
        (Word::PostRefused, Icon::BadgeWarning),
        (Word::Blocked, Icon::BadgeWarning),
    ] {
        let state = crate::egui_app::tree_state::row_state(word, "proof");
        assert_eq!(state.badge, Some(icon), "{word:?}");
    }
}
