//! The Auto row over the app's one seed law (#6888): `auto_opt` draws a
//! field whose `None` is the derived figure, seeds it from the app law
//! (`operation::auto_seed`) when Auto turns off, and holds the toggle off
//! where that law refuses. Split from `form` - the row and the law it
//! asks, not the property grid - because `form` is at the 400-line law.
//! `mod.rs` re-exports it, so every page keeps calling `layout::auto_opt`.
//! Provenance: our own layout code over egui's checkbox and label (the
//! vendored egui 0.36 docs); no vendor material or text.

use egui::{Checkbox, Label, RichText, Ui};

use camcraft_app::operation::Seed;

use super::form::{CTRL_W, prop_row};

/// [`auto_value`](super::form::auto_value) for a field the model keeps as an `Option`: `None` is
/// the derived figure. Auto on writes `None`; off seeds `Some(seed)` for
/// `edit` to draw. Returns whether the value moved this frame.
///
/// `seed` is the app's own law (`operation::auto_seed`, #6888): the page
/// never holds a number of its own. Where the law refuses - a kind without
/// the field, or a seed whose datum this operation does not state - a row
/// on Auto keeps its toggle disabled and says why, so no row ever starts
/// from a stand-in figure. A stated row can always go back to Auto.
pub fn auto_opt(
    ui: &mut Ui,
    label: &str,
    toggle: &str,
    v: &mut Option<f64>,
    derived: &str,
    seed: Seed,
    edit: impl FnOnce(&mut Ui, &mut f64),
) -> bool {
    let before = *v;
    #[cfg(test)]
    super::auto_probe::record(label, &seed);
    // In a card the automatic value stands in the field's place. A law that
    // refuses keeps the row below, which says why.
    if super::in_card(ui) && (v.is_some() || seed.refusal().is_none()) {
        match v {
            Some(x) => {
                if typed_row(ui, label, toggle, derived, |ui| edit(ui, x)).0 {
                    *v = None;
                }
            }
            None => {
                if automatic_row(ui, label, toggle, derived) {
                    *v = seed.number().ok();
                }
            }
        }
        return *v != before;
    }
    prop_row(ui, label, |ui| {
        let mut auto = v.is_none();
        // A refusal stops only Auto -> stated (no number to seed), and the
        // note below says why. Back to Auto writes `None`: no seed needed.
        let locked = auto && seed.refusal().is_some();
        let toggle_box = ui.add_enabled(!locked, Checkbox::new(&mut auto, toggle));
        if auto && !locked {
            // #6443: on Auto the toggle is the row's only control.
            super::field_ring::claim_focus(ui, toggle_box.id);
        }
        if toggle_box.changed() {
            *v = if auto { None } else { seed.number().ok() };
        }
        match v {
            Some(x) => edit(ui, x),
            None => {
                let note = match seed.refusal() {
                    Some(why) => why.to_string(),
                    None => derived.to_owned(),
                };
                ui.add_enabled(false, Label::new(RichText::new(note).weak()));
            }
        }
    });
    *v != before
}

/// The row of an automatic value in a card: one button in the field's
/// place says what is worked out, and a click makes the value the user's. A
/// screen reader reads the switch `toggle`, on.
fn automatic_row(ui: &mut Ui, label: &str, toggle: &str, derived: &str) -> bool {
    // "Rapid" and "rapid" are one word.
    let more = (!derived.eq_ignore_ascii_case(toggle)).then_some(derived);
    let mut under = None;
    let clicked = prop_row(ui, label, |ui| {
        let size = [super::field_width(ui, CTRL_W), ui.spacing().interact_size.y];
        let t = solidcraft_theme::Tokens::get();
        let whole = more.map_or_else(|| toggle.to_owned(), |d| format!("{toggle} \u{b7} {d}"));
        // What does not fit in the field stands whole under it.
        let shown = if super::card::words_width(ui, &whole) + 16.0 <= size[0] {
            whole
        } else {
            under = more;
            toggle.to_owned()
        };
        // Dim: a value that is there, and not the user's.
        let words = RichText::new(shown).size(t.font_label).color(t.form_dim);
        let r = ui.add_sized(size, egui::Button::new(words)).on_hover_text(format!("{toggle}: {derived}. Click to type your own value."));
        // #6443: it is the row's only control.
        super::field_ring::claim_focus(ui, r.id);
        switch(ui, r.id, toggle, derived, true);
        r.clicked()
    });
    match under {
        Some(words) => super::fact(ui, words),
        // The widgets below keep their ids in both forms.
        None => ui.skip_ahead_auto_ids(1),
    }
    clicked
}

/// The row of a typed value in a card: the field with the dot of a typed value,
/// and inside its right end, or under it, the way back to the automatic value (the switch
/// `toggle`, off). Gives whether the way back was clicked, and the place of the
/// field.
fn typed_row(ui: &mut Ui, label: &str, toggle: &str, derived: &str, edit: impl FnOnce(&mut Ui)) -> (bool, egui::Rect) {
    let field = prop_row(ui, label, |ui| {
        let from = ui.cursor().left();
        edit(ui);
        let row = ui.min_rect();
        egui::Rect::from_min_max(egui::pos2(from, row.top()), row.max)
    });
    let id = super::row_id::of(ui, &format!("{label}, automatic"));
    super::typed_dot(ui, id, field, &format!("typed: {toggle} at the right of the field gives the automatic value back"));
    let t = solidcraft_theme::Tokens::get();
    let words = RichText::new(toggle).size(t.font_small).color(t.form_dim).underline();
    // A press that starts on the button is the button's, also when it is pulled: the number
    // under it never moves.
    let back = egui::Button::new(words).frame(false).small().sense(egui::Sense::click_and_drag());
    let inside = super::fits_beside(ui, field, toggle);
    let (room, side) = if inside {
        let mark = crate::egui_app::fields::numeric::drag::make_room(ui, field, super::card::words_width(ui, toggle) + 4.0);
        let room = egui::Rect::from_min_max(egui::pos2(field.center().x, field.top()), egui::pos2(field.right() - 4.0 - mark, field.bottom()));
        (room, egui::Layout::right_to_left(egui::Align::Center))
    } else {
        // No room beside the number: under it.
        let at = egui::pos2(field.left(), ui.cursor().top());
        (egui::Rect::from_min_size(at, egui::vec2(field.width(), super::space().note)), egui::Layout::left_to_right(egui::Align::Center))
    };
    // One button in both places: a press that ends the typing, and with it the longer text, is
    // still its click.
    #[cfg(test)]
    super::short_names::probe::id(ui, id, id);
    let r = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(side).scope_id(id)).add(back).on_hover_text(format!("Back to automatic: {derived}"));
    if !inside {
        ui.advance_cursor_after_rect(room);
        // The widgets below keep their ids in both forms.
        ui.skip_ahead_auto_ids(1_usize.wrapping_neg());
    }
    switch(ui, r.id, toggle, derived, false);
    (r.clicked(), field)
}

/// The node of the automatic value: a switch, as its check box is elsewhere.
fn switch(ui: &Ui, id: egui::Id, toggle: &str, derived: &str, on: bool) {
    ui.ctx().accesskit_node_builder(id, |b| {
        b.set_role(egui::accesskit::Role::CheckBox);
        b.set_label(toggle);
        b.set_description(derived);
        b.set_toggled(if on { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False });
    });
}

/// [`super::form::auto_value`] in a card: the model's 0 is automatic.
pub(super) fn card_value(ui: &mut Ui, label: &str, toggle: &str, v: &mut f64, derived: &str, seed: f64, edit: impl FnOnce(&mut Ui, &mut f64)) -> bool {
    let before = *v;
    // #2178: a 0 on the way to a value stays the user's while the field has
    // the focus.
    let hold = ui.make_persistent_id(("camcraft.auto_value_hold", label));
    let held: bool = ui.data(|d| d.get_temp(hold)).unwrap_or(false);
    let mut editing = false;
    if *v == 0.0 && !held {
        if automatic_row(ui, label, toggle, derived) {
            *v = seed;
        }
    } else {
        let (back, field) = typed_row(ui, label, toggle, derived, |ui| edit(ui, v));
        // The focus of this field, and of no other one of the page.
        let focus = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id));
        editing = !back && focus.is_some_and(|r| field.contains(r.rect.center()));
        if back {
            *v = 0.0;
        }
    }
    ui.data_mut(|d| {
        if editing {
            d.insert_temp(hold, true);
        } else {
            d.remove::<bool>(hold);
        }
    });
    *v != before
}
