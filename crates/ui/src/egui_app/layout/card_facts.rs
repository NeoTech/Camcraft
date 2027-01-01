//! What a card says beside its fields: a dim fact inside a number field ("Z +47.000"), a
//! result line under one ("= T2 · flat end mill"), and the dot of a typed value. Kit gap: the
//! kit has no component for them, so they are painted with its tokens.
//! Provenance: our own layout rules over the SolidCraft kit's rows and tokens; no vendor
//! material.

use egui::{Align, Label, Layout, Rect, RichText, Sense, Ui, UiBuilder};

use super::consequence_indent;

/// `text`, dim, at the right end inside the number field `field`: a short form of the line
/// `whole`, which is on hover and which a screen reader reads.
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

/// `text` in `room` points: whole, or its first whole words with "\u{2026}". Nothing where not
/// one word has its room. The caller gives the whole text on hover.
pub fn whole_words<'a>(ui: &Ui, text: &'a str, font: &egui::FontId, room: f32) -> std::borrow::Cow<'a, str> {
    let fits = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), solidcraft_theme::Tokens::get().form_dim).size().x <= room;
    if fits(text) {
        return text.into();
    }
    let mut rest = text;
    while let Some((head, _)) = rest.rsplit_once(' ') {
        let form = format!("{} \u{2026}", head.trim_end_matches([' ', '\u{b7}', ',', '(', ':']));
        if fits(&form) {
            return form.into();
        }
        rest = head;
    }
    if fits("\u{2026}") { "\u{2026}".into() } else { "".into() }
}

/// Whether a button with the words `text` and a small one with `small` stand beside each other in
/// the column of the fields.
#[must_use]
pub fn buttons_fit(ui: &Ui, text: &str, small: &str) -> bool {
    let air = 4.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
    super::card::words_width(ui, text) + small_width(ui, small) + air <= super::pane_cut(ui).width() - consequence_indent(ui)
}

/// How much wider than `room` a line of the buttons `texts` is.
fn buttons_over(ui: &Ui, texts: &[&str], room: f32) -> f32 {
    let (pad, gap) = (ui.spacing().button_padding.x, ui.spacing().item_spacing.x);
    texts.iter().map(|t| super::card::words_width(ui, t) + 2.0 * pad + 2.0 + gap).sum::<f32>() - gap - room
}

/// The line of the buttons `texts` that `ui` draws next has its room: they give up the air
/// beside their words, never a word.
pub fn tighten(ui: &mut Ui, texts: &[&str]) {
    let over = buttons_over(ui, texts, ui.available_width());
    if over > 0.0 {
        let each = (over / (2.0 * texts.len() as f32)).ceil();
        let pad = &mut ui.spacing_mut().button_padding.x;
        *pad = (*pad - each).max(1.0);
    }
}

/// In a line of buttons of a narrow card, a button with the words `text` goes to the next line
/// where the rest of this one is too narrow for it: its words are never broken.
pub fn next_line(ui: &mut Ui, text: &str) {
    if ui.layout().main_wrap() && super::stacks(ui) {
        let wide = super::card::words_width(ui, text) + 2.0 * ui.spacing().button_padding.x;
        if wide > ui.available_size_before_wrap().x {
            ui.end_row();
        }
    }
}

/// The row `label` of a button with the words `text`: in the column of the fields, or from the
/// left edge where that column is too narrow for the words.
pub fn button_row<R>(ui: &mut Ui, label: &str, text: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let column = super::pane_cut(ui).width() - consequence_indent(ui);
    if !super::in_card(ui) || super::card::words_width(ui, text) + 2.0 * ui.spacing().button_padding.x + 4.0 <= column {
        return super::prop_row(ui, label, add);
    }
    if !label.is_empty() {
        super::prop_row(ui, label, |_| {});
    }
    super::in_pane(ui, |ui| ui.horizontal(add).inner)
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
        super::in_pane(ui, |ui| ui.horizontal(add).inner)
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
    if super::stacks(ui) {
        ui.label(label);
        return super::in_pane(ui, |ui| ui.horizontal(add).inner);
    }
    let room = egui::vec2(super::pane_cut(ui).width(), ui.spacing().interact_size.y);
    let indent = consequence_indent(ui);
    super::in_pane(ui, |ui| ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Center), |ui| {
        let left = ui.cursor().left();
        ui.label(label);
        ui.add_space((left + indent - ui.cursor().left()).max(0.0));
        add(ui)
    })
    .inner)
}

/// The result line "= text" under the row above, in the field column. It wraps.
pub fn result(ui: &mut Ui, text: &str) {
    note_row(ui, |ui| {
        ui.add_space(consequence_indent(ui));
        let t = solidcraft_theme::Tokens::get();
        ui.add(Label::new(RichText::new(format!("= {text}")).size(t.font_small).color(t.form_dim)).wrap());
    });
}

/// A small result line under a [`super::prop_row_wide`] row, at the indent of its
/// control column (`ctrl_w` wide), in `ink` (#5502: a height's resolved Z).
/// It wraps; it is never cut.
pub fn row_result(ui: &mut Ui, text: &str, ink: egui::Color32, ctrl_w: f32) {
    ui.horizontal(|ui| {
        let indent = (ui.available_width() - ctrl_w).max(0.0);
        ui.add_space(indent);
        ui.add(Label::new(RichText::new(text).small().color(ink)).wrap());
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
