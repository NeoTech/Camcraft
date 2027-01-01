//! The lines that a field says of itself ("Enter a finite number ..."): a row of the kit is one
//! line high and clips what does not fit, so such a line stands whole under its row.
//! Provenance: our own layout rule; no vendor material.

use std::cell::{Cell, RefCell};

use egui::{Color32, Id, Ui};

struct Line {
    field: Id,
    ink: Color32,
    words: String,
}

thread_local! {
    /// The lines of the rows that draw now, and how many rows are open.
    static LINES: RefCell<Vec<Line>> = const { RefCell::new(Vec::new()) };
    static OPEN: Cell<usize> = const { Cell::new(0) };
}

/// Draw the row `row`, and under it each line that its fields kept.
pub(super) fn under<R>(ui: &mut Ui, row: impl FnOnce(&mut Ui) -> R) -> R {
    let from = LINES.with_borrow(Vec::len);
    OPEN.set(OPEN.get().saturating_add(1));
    let out = row(ui);
    OPEN.set(OPEN.get().saturating_sub(1));
    let mine: Vec<Line> = LINES.with_borrow_mut(|l| l.drain(from.min(l.len())..).collect());
    for line in mine {
        // It takes no id from the page: the button that was pressed to end the field must be
        // the same button in the next frame.
        ui.push_id(line.field.with("line"), |ui| super::line(ui, &line.words, line.ink));
        ui.skip_ahead_auto_ids(1_usize.wrapping_neg());
    }
    out
}

/// The lines `words` of `field`, each in its ink: under its row, or under the field where there
/// is no row. They come and go at a release, not at a press (`settled`).
pub(in crate::egui_app) fn say(ui: &mut Ui, field: Id, words: Vec<(Color32, String)>) {
    let words = super::settled::settled(ui, field.with("says"), words);
    for (i, (ink, words)) in words.into_iter().enumerate() {
        let field = field.with(i);
        if OPEN.get() > 0 {
            LINES.with_borrow_mut(|l| l.push(Line { field, ink, words }));
        } else {
            // It takes no id from the page: see `under`.
            ui.push_id(field.with("line"), |ui| ui.colored_label(ink, words));
            ui.skip_ahead_auto_ids(1_usize.wrapping_neg());
        }
    }
}
