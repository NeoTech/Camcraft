//! What a card says beside its fields: a dim fact inside a number field ("Vc 185"), a
//! result line under one ("= T2 · flat end mill"), the dot of a typed value, and a value
//! that is read only, with a link to where it is edited. Kit gap: the kit has no component
//! for the first three, so they are painted with its tokens.
//! Provenance: our own layout rules over the SolidCraft kit's rows and tokens; no vendor
//! material.

use egui::{Align, Label, Layout, Rect, RichText, Sense, Ui, UiBuilder};

use super::{CTRL_W, consequence_indent, prop_row};

/// `text`, dim, at the right end inside the number field `field`, with `help` on hover.
/// Where the text `own` of the field needs the room, and while the field has the keys, it is
/// in the hover of the row.
pub fn beside(ui: &mut Ui, field: &egui::Response, own: &str, text: &str, help: &str) {
    let t = solidcraft_theme::Tokens::get();
    let at = field.rect;
    if field.has_focus() || !fits_beside(ui, field, own, text) {
        super::hint(ui, text);
        return;
    }
    let mark = crate::egui_app::fields::numeric::drag::make_room(ui, at, small_width(ui, text) + 6.0);
    let room = Rect::from_min_max(egui::pos2(at.left() + 12.0, at.top()), egui::pos2(at.right() - 6.0 - mark, at.bottom()));
    let mut child = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::right_to_left(Align::Center)));
    // Hover only: a click there is one in the field.
    child.add(Label::new(RichText::new(text).size(t.font_small).color(t.form_dim)).selectable(false).sense(Sense::hover())).on_hover_text(help);
}

/// [`beside`] for a short form of the line `whole`, which a screen reader reads.
pub fn beside_short(ui: &mut Ui, field: &egui::Response, text: &str, whole: &str) {
    let t = solidcraft_theme::Tokens::get();
    let mark = crate::egui_app::fields::numeric::drag::make_room(ui, field.rect, small_width(ui, text) + 6.0);
    let room = Rect::from_min_max(field.rect.min, egui::pos2(field.rect.right() - 6.0 - mark, field.rect.bottom()));
    let mut child = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::right_to_left(Align::Center)));
    let r = child.add(Label::new(RichText::new(text).size(t.font_small).color(t.form_dim)).selectable(false).sense(Sense::hover()));
    reads_as(&r.on_hover_text(whole), whole);
}

/// The label `r` shows a short form: a screen reader reads `whole`.
pub(crate) fn reads_as(r: &egui::Response, whole: &str) {
    r.ctx.accesskit_node_builder(r.id, |b| {
        b.set_label(whole);
        b.set_value(whole);
    });
}

/// The width of the quiet word `text`.
fn small_width(ui: &Ui, text: &str) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    ui.painter().layout_no_wrap(text.to_owned(), egui::FontId::proportional(t.font_small), t.form_dim).size().x
}

/// Whether `text` has its room in `field` after the text `own` of the field.
#[must_use]
pub fn fits_beside(ui: &Ui, field: &egui::Response, own: &str, text: &str) -> bool {
    let t = solidcraft_theme::Tokens::get();
    let wide = |words: &str, size: f32| ui.painter().layout_no_wrap(words.to_owned(), egui::FontId::proportional(size), t.form_dim).size().x;
    wide(own, t.font_label) + wide(text, t.font_small) + 16.0 <= field.rect.width()
}

/// The row of a dim line: in a card it is as high as its text, not as a field.
pub(super) fn note_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        if super::in_card(ui) {
            ui.spacing_mut().interact_size.y = super::space().note;
        }
        ui.horizontal(add).inner
    })
    .inner
}

/// [`line`] for a short form of `whole`, which a screen reader reads.
pub fn short_line(ui: &mut Ui, text: &str, whole: &str, ink: egui::Color32) {
    note_row(ui, |ui| {
        ui.add_space(consequence_indent(ui));
        let t = solidcraft_theme::Tokens::get();
        let r = ui.add(Label::new(RichText::new(text).size(t.font_small).color(ink)).wrap());
        reads_as(&r.on_hover_text(whole), whole);
    });
}

/// A line of `ink` in the field column that belongs to the row above. It wraps.
pub fn line(ui: &mut Ui, text: &str, ink: egui::Color32) {
    note_row(ui, |ui| {
        ui.add_space(consequence_indent(ui));
        let t = solidcraft_theme::Tokens::get();
        ui.add(Label::new(RichText::new(text).size(t.font_small).color(ink)).wrap());
    });
}

/// A fact that belongs to no one field ("= 64.000 x 53.720 x 29.000 mm" under the sizes of
/// the stock): in a card a dim line in the field column, elsewhere a plain line.
pub fn fact(ui: &mut Ui, text: &str) {
    if super::in_card(ui) {
        line(ui, text, solidcraft_theme::Tokens::get().form_dim);
    } else {
        ui.label(text);
    }
}

/// A row whose controls keep their own names (buttons, a choice of words): the label in the
/// label column, the controls from the field column on.
pub fn plain_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let room = egui::vec2(super::pane_cut(ui).width(), ui.spacing().interact_size.y);
    let indent = consequence_indent(ui);
    ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Center), |ui| {
        let left = ui.cursor().left();
        ui.label(label);
        ui.add_space((left + indent - ui.cursor().left()).max(0.0));
        add(ui)
    })
    .inner
}

/// The result line "= text" under the row above, in the field column. It wraps.
pub fn result(ui: &mut Ui, text: &str) {
    note_row(ui, |ui| {
        ui.add_space(consequence_indent(ui));
        let t = solidcraft_theme::Tokens::get();
        ui.add(Label::new(RichText::new(format!("= {text}")).size(t.font_small).color(t.form_dim)).wrap());
    });
}

/// The dot of a typed value in the left edge of `field`; `words` say what it means.
pub fn typed_dot(ui: &Ui, field: Rect, words: &str) {
    let t = solidcraft_theme::Tokens::get();
    let r = t.space_2;
    let at = egui::pos2(field.left() + r + 1.0, field.center().y);
    ui.painter().circle_filled(at, r, t.pref_note);
    let hit = Rect::from_center_size(at, egui::vec2(2.0 * r + 4.0, field.height()));
    ui.interact(hit, ui.scope_id().with(("typed-dot", words)), Sense::hover()).on_hover_text(words);
}

/// A read-only value with the link `link` at the right of its row. Was it clicked?
pub fn value_link(ui: &mut Ui, label: &str, value: &str, link: &str) -> bool {
    prop_row(ui, label, |ui| {
        // The link takes its place first: a long value wraps in what is left.
        let width = ui.available_width().max(CTRL_W);
        ui.allocate_ui_with_layout(egui::vec2(width, ui.spacing().interact_size.y), Layout::right_to_left(Align::Center), |ui| {
            let clicked = ui.link(format!("{link} \u{203a}")).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(value).wrap()));
            clicked
        })
        .inner
    })
}
