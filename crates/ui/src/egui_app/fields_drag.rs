//! What shows that a number is changed by a drag: an up-down pointer over its field, a
//! quiet mark at the right end of the field, and while the drag runs a label with the step.
//! The mark is paint only: a click there is a click in the field. It gives way to the words
//! of the field: where there is no room for both, there is no mark.
//! Provenance: our own drawing with SolidCraft's kit tokens over egui's documented
//! `DragValue` (a drag up or to the right is more, Shift is a tenth of the step).

use std::cell::Cell;

use egui::{Color32, CursorIcon, FontId, Id, Pos2, Rect, Response, Shape, Stroke, Ui, Vec2, layers::ShapeIdx};

/// The room of the mark at the right end of a field, in points.
const MARK_W: f32 = 12.0;
/// The least gap between two things in a field.
const GAP: f32 = 8.0;

/// The mark that was painted last: its pass, its field, where the number ends, and its paint.
#[derive(Clone, Copy)]
struct Mark {
    pass: u64,
    field: Rect,
    number_end: f32,
    paint: Option<[ShapeIdx; 2]>,
}

thread_local! {
    static LAST: Cell<Option<Mark>> = const { Cell::new(None) };
    /// The field that was drawn last, and where its text ends.
    static END: Cell<Option<(u64, Rect, f32)>> = const { Cell::new(None) };
}

fn width(ui: &Ui, text: &str) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(t.font_label), t.form_ink).size().x
}

/// A step as the label says it, with its first two digits at any size: "0.1", "0.0039", "0.00001".
pub(in crate::egui_app) fn step(v: f64) -> String {
    format!("{v:.1e}").parse::<f64>().unwrap_or(v).to_string()
}

/// The label of a pull. A step of a whole number is a whole number; with Shift it only goes slower.
pub(in crate::egui_app) fn steps(speed: f64, suffix: &str, whole: bool) -> String {
    let fine = speed / 10.0;
    if whole && fine.fract() != 0.0 {
        return format!("up is more \u{b7} step {}{suffix} \u{b7} Shift is slower", step(speed.round().max(1.0)));
    }
    format!("up is more \u{b7} step {}{suffix} \u{b7} Shift {}{suffix}", step(speed), step(fine))
}

fn pulled_key() -> Id {
    Id::unique("numeric-pulled")
}

/// Whether the number of a field is pulled now. Not any more from the frame on that has the
/// release, Esc, a pointer that is gone or a window that lost the keys, and where the field
/// was not drawn in the last pass.
pub(in crate::egui_app) fn pulled(ctx: &egui::Context) -> bool {
    let Some((field, pass)) = ctx.data(|d| d.get_temp::<(Id, u64)>(pulled_key())) else { return false };
    ctx.cumulative_pass_nr() <= pass.saturating_add(1) && ctx.dragged_id() == Some(field) && ctx.input(|i| i.focused && i.pointer.latest_pos().is_some())
}

/// Show that the number of the field `r` is changed by a drag of `speed` for each point.
/// `shown` is the text of the field with its unit `suffix`; a `whole` number has no decimals.
pub(super) fn show(ui: &Ui, r: &Response, shown: &str, suffix: &str, speed: f64, whole: bool) {
    LAST.set(None);
    typing(ui, r.rect, shown);
    // From the pointer over it on: the first frame of a pull is one of the pull too.
    if r.hovered() || r.is_pointer_button_down_on() || r.dragged() {
        let pass = ui.ctx().cumulative_pass_nr();
        ui.data_mut(|d| d.insert_temp(pulled_key(), (r.id, pass)));
    }
    if !r.enabled() || r.has_focus() {
        return;
    }
    let hot = r.hovered() || r.dragged();
    if hot {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if r.dragged() {
        r.show_tooltip_text(steps(speed, suffix, whole));
    }
    let t = solidcraft_theme::Tokens::get();
    let field = r.rect;
    let number_end = field.left() + t.space_6 + width(ui, shown);
    let paint = (number_end + GAP + MARK_W <= field.right()).then(|| {
        let ink = if hot { t.form_ink } else { t.form_dim.gamma_multiply(0.75) };
        let at = Pos2::new(field.right() - MARK_W * 0.5 - 2.0, field.center().y);
        [-1.0, 1.0].map(|down| ui.painter().add(arrow(at + Vec2::new(0.0, 3.5 * down), down, ink)))
    });
    LAST.set(Some(Mark { pass: ui.ctx().cumulative_pass_nr(), field, number_end, paint }));
}

/// The text of the field at `field` is `text` now, its number or what the user types there.
pub(super) fn typing(ui: &Ui, field: Rect, text: &str) {
    let end = field.left() + solidcraft_theme::Tokens::get().space_6 + width(ui, text);
    END.set(Some((ui.ctx().cumulative_pass_nr(), field, end)));
}

/// Whether a word of `wide` points has its room at the right end of `field`, the row's place of
/// the field that was drawn just now, and stays clear of each digit, the sign and the unit.
#[must_use]
pub(in crate::egui_app) fn fits(ui: &Ui, field: Rect, wide: f32) -> bool {
    END.get().is_some_and(|(pass, at, end)| pass == ui.ctx().cumulative_pass_nr() && field.contains(at.center()) && end + GAP + wide + 4.0 <= field.right())
}

/// Whether the text of the field that was drawn just now is wider than the field.
#[must_use]
pub(super) fn cut() -> bool {
    END.get().is_some_and(|(_, at, end)| end > at.right() - 2.0)
}

/// A small arrow at `at`, up for -1 and down for 1.
fn arrow(at: Pos2, down: f32, ink: Color32) -> Shape {
    let (w, h) = (3.0, 1.8 * down);
    Shape::convex_polygon(vec![at + Vec2::new(-w, -h), at + Vec2::new(w, -h), at + Vec2::new(0.0, h)], ink, Stroke::NONE)
}

/// The room that a word of `wide` points leaves free at the right end of `field`, the row's
/// place of the field that was drawn just now: that of the mark, or none and the mark goes, where the field has not the
/// room for its number, the word and the mark.
pub(in crate::egui_app) fn make_room(ui: &Ui, field: Rect, wide: f32) -> f32 {
    let Some(mark) = LAST.get().filter(|m| m.pass == ui.ctx().cumulative_pass_nr() && field.contains(m.field.center()) && (m.field.right() - field.right()).abs() < 1.0) else { return 0.0 };
    let Some(paint) = mark.paint else { return 0.0 };
    if mark.number_end + GAP + wide + MARK_W <= field.right() {
        return MARK_W;
    }
    for i in paint {
        ui.painter().set(i, Shape::Noop);
    }
    LAST.set(Some(Mark { paint: None, ..mark }));
    0.0
}
