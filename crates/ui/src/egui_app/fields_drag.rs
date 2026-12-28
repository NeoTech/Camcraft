//! What shows that a number is changed by a drag: an up-down pointer over its field, a
//! quiet mark at the right end of the field, and while the drag runs a label with the step.
//! The mark is paint only: a click there is a click in the field. It gives way to the words
//! of the field: where there is no room for both, there is no mark.
//! Provenance: our own drawing with SolidCraft's kit tokens over egui's documented
//! `DragValue` (a drag up or to the right is more, Shift is a tenth of the step).

use std::cell::Cell;

use egui::{Color32, CursorIcon, FontId, Pos2, Rect, Response, Shape, Stroke, Ui, Vec2, layers::ShapeIdx};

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
}

fn width(ui: &Ui, text: &str) -> f32 {
    let t = solidcraft_theme::Tokens::get();
    ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(t.font_label), t.form_ink).size().x
}

/// A step as the label says it: "0.1", "0.0039".
fn step(v: f64) -> String {
    let text = format!("{v:.4}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    text.to_owned()
}

/// Show that the number of the field `r` is changed by a drag of `speed` for each point.
/// `shown` is the text of the field with its unit `suffix`.
pub(super) fn show(ui: &Ui, r: &Response, shown: &str, suffix: &str, speed: f64) {
    LAST.set(None);
    if !r.enabled() || r.has_focus() {
        return;
    }
    let hot = r.hovered() || r.dragged();
    if hot {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if r.dragged() {
        r.show_tooltip_text(format!("up is more \u{b7} step {}{suffix} \u{b7} Shift {}{suffix}", step(speed), step(speed / 10.0)));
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
