//! #5498: the Browser row's state column (word and glyph, never truncated),
//! the Machine "not set" warning and the setup hint of revD.
//! Gate map: covers ui::egui_app::browser_tree (row_state, machine row,
//! setup hint), tree_state and painted::tree (the state column).
//! Provenance: our own tests; no HSMWorks material involved.

use super::pane_fold::{harness as blank, seeded};
use super::*;
use crate::egui_app::browser_tree::{self, row_state, row_state_glyph, row_tag};
use crate::egui_app::icons::Icon;
use crate::egui_app::theme::{Tokens, clamp};
use crate::egui_app::tree_state::{RowState, Tone};
use crate::operation_state::{OperationState, Word};

const ALL: [Word; 6] = [Word::Blocked, Word::Never, Word::Stale, Word::PostRefused, Word::Review, Word::UpToDate];

/// The Browser card's width at the two target screens: about 248 pt at
/// 1366 x 768 (revD) and 220 pt at 1024 x 640.
const CARD_WIDTHS: [f32; 2] = [248.0, 220.0];

fn long_name() -> String {
    "Finish the outer contour of the cam plate with the small tool ".chars().take(60).collect()
}

/// The two text shapes of a one-row tree: (label right edge, state word
/// rect) in screen points.
fn paint_one(width: f32, state: RowState) -> (f32, egui::Rect, f32) {
    let pal = Tokens::DARK;
    let rows = vec![painted::Row {
        label: long_name(),
        suffix: String::new(),
        kind: painted::Kind::Op,
        icon: None,
        badge: None,
        state: Some(state.clone()),
        selected: false,
        hidden: false,
        depth: 2,
    }];
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(width, 20.0));
    let mut h = Harness::builder().with_size(Vec2::new(width + 40.0, 60.0)).build_ui(move |ui| {
        painted::tree(ui, rect, &rows, &pal, None);
    });
    h.run_steps(2);
    let mut label_right = None;
    let mut word = None;
    for c in &h.output().shapes {
        let mut stack = vec![c.shape.clone()];
        while let Some(s) = stack.pop() {
            match s {
                egui::Shape::Vec(v) => stack.extend(v),
                egui::Shape::Text(t) if t.galley.text() == state.word => {
                    word = Some(egui::Rect::from_min_size(t.pos, t.galley.size()));
                }
                egui::Shape::Text(t) if t.galley.text().starts_with("Finish") => {
                    label_right = Some(t.pos.x + t.galley.size().x);
                }
                _ => {}
            }
        }
    }
    (label_right.expect("the name is drawn"), word.expect("the state word is drawn in full"), rect.right())
}

#[test]
fn the_state_word_is_never_truncated_at_1366_and_1024() {
    let pal = Tokens::DARK;
    let reserve = clamp::range(pal.tree_eye_reserve, clamp::EYE_RESERVE);
    let glyph = clamp::range(pal.tree_glyph_px, clamp::GLYPH) * 0.75;
    for width in CARD_WIDTHS {
        for word in ALL {
            let (label_right, word_rect, right) = paint_one(width, row_state(word, "2D Contour", None));
            // The column's right edge is at the row's right inset (before the eye).
            let col_right = word_rect.right() + 4.0 + glyph;
            assert!((col_right - (right - reserve)).abs() < 1.0, "{word:?} at {width}: {col_right} vs {}", right - reserve);
            // The name took the cut: it ends before the word starts.
            assert!(label_right <= word_rect.left() + 0.5, "{word:?} at {width}: name {label_right} word {}", word_rect.left());
        }
    }
}

#[test]
fn each_state_has_a_word_and_a_glyph_from_operation_state() {
    let table = [
        (Word::UpToDate, "current", Icon::BadgeOk),
        (Word::Never, "never", Icon::BadgeNever),
        (Word::Stale, "stale", Icon::BadgeStale),
        (Word::Review, "review", Icon::BadgeWarning),
        (Word::PostRefused, "refused", Icon::BadgeWarning),
        (Word::Blocked, "blocked", Icon::BadgeWarning),
    ];
    for (word, text, glyph) in table {
        assert_eq!(row_tag(word), text);
        assert_eq!(row_state_glyph(word), glyph);
        let st = row_state(word, "2D Contour", None);
        assert_eq!((st.word, st.glyph), (text, glyph));
    }
    // The seed's row reads the same word as OperationState says.
    let h = seeded();
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("seed op");
    let os = OperationState::of(w, &e);
    let (rows, _) = panes::browser_rows(&h.state().state);
    let st = rows.iter().find(|r| r.label == "Contour1").and_then(|r| r.state.clone()).expect("state column");
    assert_eq!((st.word, st.glyph), (row_tag(os.word), row_state_glyph(os.word)));
    assert_eq!(st.word, "refused", "the seed's shank hits stop the post");
    // The accessible name carries the word.
    assert_eq!(h.get_by_label("Browser: Contour1").value().as_deref(), Some("refused"));
}

#[test]
fn a_missing_machine_shows_not_set_with_a_warning() {
    assert!(browser_tree::machine_missing(&(String::new(), None)));
    assert!(!browser_tree::machine_missing(&("mill.mch".to_owned(), None)));
    let h = blank();
    let (rows, _) = panes::browser_rows(&h.state().state);
    let row = rows.iter().find(|r| r.label == "Machine").expect("Machine row");
    let st = row.state.as_ref().expect("the warning");
    assert_eq!((st.word, st.glyph, st.tone), ("not set", Icon::BadgeWarning, Tone::Warn));
    assert!(row.suffix.is_empty(), "no second 'no machine' text: {}", row.suffix);
    assert_eq!(h.get_by_label("Browser: Machine").value().as_deref(), Some("not set"));
}

#[test]
fn the_setup_hint_shows_while_the_program_has_no_operation() {
    let h = blank();
    assert!(browser_tree::setup_hint_shown(&h.state().state));
    assert!(h.query_by_label_contains(browser_tree::SETUP_HINT).is_some(), "the hint is drawn");
    let s = seeded();
    assert!(!browser_tree::setup_hint_shown(&s.state().state));
    assert!(s.query_by_label_contains(browser_tree::SETUP_HINT).is_none());
}

/// Review of #5532: a selected row paints its state word in the body ink
/// (it sits on `selection_bg`), an unselected warn row in the warn ink.
#[test]
fn a_selected_row_paints_the_state_word_in_the_body_ink() {
    for pal in [Tokens::DARK, Tokens::LIGHT] {
        for selected in [true, false] {
            let state = row_state(Word::Stale, "2D Contour", None);
            let rows = vec![painted::Row {
                label: "Op".into(),
                suffix: String::new(),
                kind: painted::Kind::Op,
                icon: None,
                badge: None,
                state: Some(state.clone()),
                selected,
                hidden: false,
                depth: 2,
            }];
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(248.0, 20.0));
            let mut h = Harness::builder().with_size(Vec2::new(300.0, 60.0)).build_ui(move |ui| {
                painted::tree(ui, rect, &rows, &pal, None);
            });
            h.run_steps(2);
            let mut ink = None;
            for c in &h.output().shapes {
                let mut stack = vec![c.shape.clone()];
                while let Some(s) = stack.pop() {
                    match s {
                        egui::Shape::Vec(v) => stack.extend(v),
                        egui::Shape::Text(t) if t.galley.text() == state.word => {
                            ink = t.galley.job.sections.first().map(|s| s.format.color);
                        }
                        _ => {}
                    }
                }
            }
            let want = if selected { pal.text } else { pal.warn_ink };
            assert_eq!(ink, Some(want), "selected={selected}");
        }
    }
}
