//! The way out of a refusal that asks for the retract of the post (LinuxCNC): the button
//! "Set Retract" brings its row of the Post window into view, with a mark. The window has
//! a memory of its own for it: an operation page can be open beside the window, and it
//! ends each request and each mark of another page (`field_find`, `field_mark`).
//! Provenance: our own design; no vendor material.

use egui::{Align, Context, Id, Rect, Stroke, StrokeKind, Ui};

/// The title that the LinuxCNC post gives the row.
pub(crate) const ROW: &str = "Retract before tool change and at the end";

/// The words of a refusal that names the row as its way out.
pub(crate) const WAY_OUT: &str = "post option Retract";

/// How many frames the window scrolls to the row. Then the user has the scroll.
const SCROLLS: u64 = 20;

#[derive(Clone, Copy)]
struct Asked {
    since: u64,
    seen: u64,
    /// The document revision: with another one the refusal can be over.
    doc: u64,
}

fn key() -> Id {
    Id::unique("camcraft.post-window-retract")
}

/// Ask the Post window for the row.
pub(crate) fn ask(ctx: &Context, doc: u64) {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(key(), Asked { since: now, seen: now, doc }));
    ctx.request_repaint();
}

/// The Settings tab of the Post window draws this frame, before its rows. A closed
/// window and a changed document end the request.
pub(crate) fn on_page(ctx: &Context, doc: u64) {
    let Some(mut asked) = ctx.data(|d| d.get_temp::<Asked>(key())) else { return };
    let now = ctx.cumulative_frame_nr();
    // The window opens a few frames after the button in Issues.
    if asked.doc != doc || now.saturating_sub(asked.seen) > 3 {
        ctx.data_mut(|d| d.remove::<Asked>(key()));
        return;
    }
    asked.seen = now;
    ctx.data_mut(|d| d.insert_temp(key(), asked));
}

/// The row with this title was drawn at `row`.
pub(crate) fn drew(ui: &Ui, title: &str, row: Rect) {
    if title != ROW {
        return;
    }
    let Some(asked) = ui.data(|d| d.get_temp::<Asked>(key())) else { return };
    let now = ui.ctx().cumulative_frame_nr();
    if now.saturating_sub(asked.since) <= SCROLLS {
        ui.scroll_to_rect(row, Some(Align::Center));
        ui.ctx().request_repaint();
    }
    let t = solidcraft_theme::Tokens::get();
    ui.painter().rect_stroke(row, t.control_radius, Stroke::new(1.5, t.warning), StrokeKind::Inside);
}

/// Whether the row has the mark.
#[cfg(test)]
pub(crate) fn marked(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Asked>(key())).is_some()
}
