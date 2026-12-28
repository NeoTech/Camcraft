//! The controls that long pick lists share: a list of more than eight rows
//! folds behind "Show all", a long open list scrolls, and "Clear" drops a
//! whole list in one step.
//! Provenance: our own page law, from the walk of the Geometry lists; no vendor material.
use super::{list_row, small_button};
use egui::Ui;

/// A list of this many rows or fewer is always open.
pub(crate) const INLINE: usize = 8;

/// Rows that a long list shows while it scrolls.
const WINDOW_ROWS: f32 = 6.0;

/// Whether the rows of the list are drawn. Up to eight rows the list is
/// open. A longer list shows its count and the button "Show all" or
/// "Fold list"; only that choice is view state, never a command.
pub(crate) fn expanded(ui: &mut Ui, name: &str, count: usize, noun: &str) -> bool {
    if count <= INLINE {
        return true;
    }
    let id = ui.scope_id().with(("show_picks", name, noun));
    let mut shown = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        list_row(ui, format!("{count} {noun}"));
        if small_button(ui, if shown { "Fold list" } else { "Show all" }).clicked() {
            shown = !shown;
            ui.data_mut(|d| d.insert_temp(id, shown));
        }
    });
    shown
}

/// "Clear", drawn only when the list has something to drop.
pub(crate) fn clear(ui: &mut Ui, count: usize, tip: &str) -> bool {
    count != 0 && small_button(ui, "Clear").on_hover_text(tip).clicked()
}

/// Rows of one height: only the rows in view are built. `draw` gets the
/// range inside the whole list, so an index stays the index of the pick
/// after a scroll.
pub(crate) fn rows(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, count: usize, draw: impl FnOnce(&mut Ui, std::ops::Range<usize>)) {
    if count <= INLINE {
        draw(ui, 0..count);
        return;
    }
    let height = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Body));
    egui::ScrollArea::vertical()
        .id_salt(("pick_rows", key))
        .max_height(WINDOW_ROWS * (height + ui.spacing().item_spacing.y))
        .show_rows(ui, height, count, draw);
}

/// Rows of different heights (a hole and its depths on two lines): the list
/// scrolls in a window of its own, so the buttons above it stay in place.
pub(crate) fn details(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, count: usize, draw: impl FnOnce(&mut Ui)) {
    if count <= INLINE {
        draw(ui);
    } else {
        egui::ScrollArea::vertical().id_salt(("pick_details", key)).max_height(8.0 * ui.spacing().interact_size.y).show(ui, draw);
    }
}

/// A change of a list. A page with edits that wait keeps the change in its
/// draft, and a page without edits commits it as one step to undo.
pub(crate) fn edit(state: &mut crate::state::State, change: impl FnOnce(&mut crate::state::State)) {
    let pending = state.has_page_edits();
    change(state);
    if pending {
        *state.status = "Selection cleared in the draft - Apply commits it".into();
    } else {
        state.apply_open_page("clear selection");
    }
}
