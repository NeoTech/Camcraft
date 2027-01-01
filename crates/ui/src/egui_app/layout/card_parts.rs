//! The parts of a card that are more than a row: a titled part that folds ("Clearance",
//! "Levels"), a check box with long words, and the word that says what "Auto" took, inside
//! its dropdown. Kit gap: the kit's `section` writes its title in capitals, its row cuts a
//! long caption, and its dropdown has no second text; these are drawn with its tokens.
//! Provenance: our own layout rules over the SolidCraft kit's rows and tokens; no vendor
//! material.

use std::cell::Cell;

use egui::{Align, Align2, Id, Label, Layout, Rect, Response, RichText, Sense, Ui, UiBuilder};

use super::{card, form, kit_row};

/// The room of a dropdown's arrow, in points.
const ARROW_W: f32 = 24.0;

/// A titled part of a card: the title in sentence case with the kit's chevron, which folds
/// it. The fold stands under `id`, where the kit's section keeps it.
pub(super) fn sub_group<R>(ui: &mut Ui, id: Id, title: &str, default_open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let sp = card::space();
    let mut open = form::fold_open(ui.ctx(), id, default_open);
    ui.add_space(sp.part);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(super::pane_cut(ui).width(), sp.title), Sense::click());
    let t = solidcraft_theme::Tokens::get();
    let ink = if r.hovered() { t.form_ink } else { t.form_dim };
    crate::egui_app::icons::ensure_kit_icons();
    let (font, short) = (semibold(ui, t.font_label), short_title(title));
    let shown = super::whole_words(ui, &short, &font, rect.width() - card::WORDS_X);
    #[cfg(test)]
    super::short_names::probe::form(ui, &short, &shown);
    let r = if shown == short { r } else { r.on_hover_text(&short) };
    let painter = ui.painter_at(rect);
    solidcraft_ui_kit::disclosure(&painter, egui::pos2(rect.left() + card::CHEVRON_X, rect.center().y), open, ink);
    painter.text(egui::pos2(rect.left() + card::WORDS_X, rect.center().y), Align2::LEFT_CENTER, &*shown, font, ink);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    if r.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_persisted(id, open));
    }
    ui.ctx().accesskit_node_builder(r.id, |b| b.set_expanded(open));
    // Each part is a place of its own: "Type" of the entry is not "Type" of the lead out.
    open.then(|| ui.push_id(id, add).inner)
}

/// The painted title of a part. A height has the same short name on every kind ("Clearance",
/// "Top", "Bottom"): its Z stands in the field. A screen reader, the search and a refusal keep
/// the whole name ("Clearance Z").
fn short_title(title: &str) -> String {
    title.strip_suffix(" Z").unwrap_or(title).replacen(" Z (", " (", 1)
}

/// An optional feature: one row with its box in the field column and its words after the box,
/// and its own rows under it while it is on. A click on the words folds those rows and never
/// switches the feature; the chevron before the row says so. Gives whether the box was changed.
pub(super) fn switched_group<R>(ui: &mut Ui, id: Id, title: &str, on: &mut bool, tip: &str, default_open: bool, add: impl FnOnce(&mut Ui) -> R) -> (bool, Option<R>) {
    let mut open = form::fold_open(ui.ctx(), id, default_open);
    let was = *on;
    super::row_id::is(super::row_id::of(ui, title));
    let ((changed, mut fold), field) = kit_row::row(ui, "", card::LABEL_W, None, |ui| {
        let r = solidcraft_ui_kit::checkbox(ui, "", on).on_hover_text(tip);
        // #1122: the box has no words of its own.
        r.ctx.accesskit_node_builder(r.id, |b| b.set_label(format!("Use {title}")));
        let t = solidcraft_theme::Tokens::get();
        let words = Label::new(RichText::new(title).size(t.font_label).color(t.dialog_label)).selectable(false).wrap();
        let words = ui.add(words.sense(if was { Sense::click() } else { Sense::hover() }));
        (r.changed(), words.clicked())
    });
    #[cfg(test)]
    super::short_names::probe::form(ui, title, title);
    #[cfg(test)]
    super::short_names::probe::words(ui, title, !tip.is_empty());
    if was {
        let left = if card::stacks(ui) { field.right() - 2.0 * card::CHEVRON_X } else { field.left() - kit_row::label_gap() - card::LABEL_W };
        let ink = solidcraft_theme::Tokens::get().form_dim;
        crate::egui_app::icons::ensure_kit_icons();
        let at = egui::pos2(left + card::CHEVRON_X, field.center().y);
        solidcraft_ui_kit::disclosure(ui.painter(), at, open, ink);
        let arrow = Rect::from_center_size(at, egui::vec2(2.0 * card::CHEVRON_X, field.height()));
        fold |= ui.interact(arrow, id.with("arrow"), Sense::click()).clicked();
    }
    if fold || (changed && *on && !open) {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_persisted(id, open));
    }
    (changed, (open && *on).then(|| ui.push_id(id, add).inner))
}

/// The kit's semibold face, or the plain one where the theme's fonts are not bound.
fn semibold(ui: &Ui, size: f32) -> egui::FontId {
    let face = solidcraft_ui_kit::type_face::semibold(size);
    if ui.ctx().fonts(|f| f.definitions().families.get(&face.family).is_some_and(|v| !v.is_empty())) { face } else { egui::FontId::proportional(size) }
}

/// The check box `label` of a card, where its words are wider than the label column: the box
/// stands at the left of the field column and the words after it, whole. `None`: they fit,
/// and the row is as every other one.
pub(super) fn long_check(ui: &mut Ui, label: &str, value: &mut bool) -> Option<Response> {
    if !card::in_card(ui) || !card::stacks(ui) && card::words_width(ui, label) <= card::LABEL_W {
        return None;
    }
    // A row keeps the height that it grew to: words on two lines are another row than on one.
    let two_lines = card::words_width(ui, label) + 28.0 > super::pane_cut(ui).width() - super::form::consequence_indent(ui);
    super::row_id::is(super::row_id::of(ui, label));
    super::row_id::two_lines(two_lines);
    let (r, _) = kit_row::row(ui, "", card::LABEL_W, None, |ui| {
        let mut r = solidcraft_ui_kit::checkbox(ui, "", value);
        let t = solidcraft_theme::Tokens::get();
        // The box carries the name; its words are paint and a place to click.
        let galley = ui.painter().layout(label.to_owned(), egui::FontId::proportional(t.font_label), t.dialog_label, ui.available_width().max(40.0));
        let (at, words) = ui.allocate_exact_size(galley.size(), Sense::click());
        ui.painter().galley(at.min, galley, t.dialog_label);
        let words = match kit_row::open_help() {
            Some(text) => words.on_hover_text(&*text),
            None => words,
        };
        if words.clicked() {
            *value = !*value;
            r.mark_changed();
            ui.ctx().request_repaint();
        }
        r
    });
    #[cfg(test)]
    super::short_names::probe::form(ui, label, label);
    #[cfg(test)]
    super::short_names::probe::words(ui, label, false);
    r.ctx.accesskit_node_builder(r.id, |b| b.set_label(label));
    Some(r)
}

thread_local! {
    /// The dropdown that a card drew last: the pass, its place, and the width of its text.
    static LAST: Cell<Option<(u64, Rect, f32)>> = const { Cell::new(None) };
}

/// Note the dropdown `r`, which shows `text`, for the word of "Auto" after it.
pub fn note_dropdown(ui: &Ui, r: &Response, text: &str) {
    if card::in_card(ui) {
        LAST.set(Some((ui.ctx().cumulative_pass_nr(), r.rect, card::words_width(ui, text))));
    }
}

/// A note that says what "Auto" took ("Auto -> Waterline: the outline is round ..."), under
/// its dropdown: in a card the word stands dim inside the dropdown and the whole note is the
/// help of the row. False: it is no such note, or there is no room, and it needs its line.
pub(super) fn auto_word(ui: &mut Ui, note: &str) -> bool {
    let Some(rest) = note.strip_prefix("Auto -> ").filter(|_| card::in_card(ui)) else { return false };
    let Some((pass, field, own)) = LAST.get() else { return false };
    if pass != ui.ctx().cumulative_pass_nr() || !(0.0..=8.0).contains(&(ui.cursor().top() - field.bottom())) {
        return false;
    }
    // The word, and what it was picked for where the note says a number ("Drill, depth 3.000").
    let word = rest.split(": ").next().unwrap_or(rest).trim_end_matches('.');
    let word = match word.split_once(" for ") {
        Some((name, why)) => why.split_once("a depth of ").map_or_else(|| name.to_owned(), |(_, depth)| format!("{name}, depth {depth}")),
        None => word.to_owned(),
    };
    let word = format!("\u{b7} {}", word.trim());
    if own + card::words_width(ui, &word) + ARROW_W + 20.0 > field.width() {
        return false;
    }
    let t = solidcraft_theme::Tokens::get();
    let room = Rect::from_min_max(field.min, egui::pos2(field.right() - ARROW_W, field.bottom()));
    let mut child = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::right_to_left(Align::Center)));
    let r = child.add(Label::new(RichText::new(word).size(t.font_small).color(t.form_dim)).selectable(false).sense(Sense::hover()));
    super::reads_as(&r, note);
    super::hint(ui, note);
    true
}
