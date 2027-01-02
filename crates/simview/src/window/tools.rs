//! The tool list of the window (#9456), under the NC listing: each tool that
//! the caller or the job stated, as the checks read it, with a mark at the
//! tool of the playhead. A row opens the pop-up of its tool (`popup`), which
//! has a drawing of the tool and its sizes. The list and the pop-up show the
//! tools: they change none, and they judge none.
//! Provenance: our own list over egui's panel and scroll area.

use egui::text::{LayoutJob, TextWrapping};
use egui::{Align2, Id, Role, ScrollArea, Sense, Stroke, StrokeKind, TextFormat, TextStyle, Ui, WidgetInfo, pos2, vec2};

use super::{View, look, rounded, weak};
use crate::playback::Playback;
use crate::viewer::{End, Model, ToolRow};

mod drawing;
mod popup;

pub(super) use popup::show as popup;

/// The most rows of the list that show at one time: more tools scroll.
const ROWS: usize = 4;
/// The room over and under the text of a row, and between two columns.
const ROW_PAD: f32 = 3.0;
const COLUMN_GAP: f32 = 8.0;
/// How far the frame of the focus is inside the edge of a row: the frame of
/// the tool of the playhead is at the edge.
const FOCUS_IN: f32 = 2.0;
/// What the pointer shows on a row, and a screen reader after its name.
const ABOUT: &str = "Show the sizes of this tool";

/// What a tool is, as the checks read it: its diameter and its end.
fn name(row: &ToolRow) -> String {
    let diameter = rounded(row.diameter);
    if row.probe {
        return format!("{diameter} mm probe");
    }
    match row.end {
        End::Flat => format!("{diameter} mm flat"),
        End::Ball => format!("{diameter} mm ball"),
        End::Bull(corner) => format!("{diameter} mm bull, corner {}", rounded(corner)),
        End::Drill(point) => format!("{diameter} mm drill, {} degrees", rounded(point)),
    }
}

/// The head of the list: what it is, how many tools are stated, and how many
/// of them the program does not use.
fn head(ui: &mut Ui, rows: &[ToolRow]) {
    let count = match rows.iter().filter(|row| row.lines.is_none()).count() {
        0 => format!("{} stated", rows.len()),
        idle => format!("{} stated, {idle} not used", rows.len()),
    };
    let dim = weak(ui.visuals());
    ui.horizontal(|ui| {
        ui.strong("Tools");
        ui.colored_label(dim, count);
    });
    ui.separator();
}

/// The list under the listing, in a panel at the lower edge of `ui`. A model
/// with no tool has no list.
pub(super) fn show(ui: &mut Ui, model: &mut Model, view: &mut View) {
    if model.tools().is_empty() {
        return;
    }
    let at = model.playback().and_then(Result::ok).and_then(Playback::tool);
    // The tool of the playhead comes into view when it changes.
    let moved = std::mem::replace(&mut view.tool_at, at) != at;
    let focus = view.tool_focus.take();
    let mut clicked = None;
    // The pane has the margin at the sides: the head is under that of the listing.
    let frame = egui::Frame::new().inner_margin(egui::Margin { top: 6, ..Default::default() });
    egui::Panel::bottom("sim-tools").frame(frame).show(ui, |ui| {
        let rows = model.tools();
        head(ui, rows);
        let font = TextStyle::Body.resolve(ui.style());
        let row_h = (ui.text_style_height(&TextStyle::Body) + 2.0 * ROW_PAD).max(ui.spacing().interact_size.y);
        let wide = |ui: &Ui, text: &str| ui.painter().layout_no_wrap(text.to_owned(), font.clone(), ui.visuals().text_color()).size().x;
        let mark_w = wide(ui, ">") + COLUMN_GAP;
        let number_w = rows.iter().map(|row| wide(ui, &format!("T{}", row.number))).fold(0.0, f32::max) + COLUMN_GAP;
        ui.spacing_mut().item_spacing.y = 0.0;
        let shown = rows.len().min(ROWS) as f32 * row_h;
        // The panel has the height of its last draw: without a least height the
        // area would keep the 64 points that egui gives it at the first draw.
        let mut area = ScrollArea::vertical().id_salt("sim-tools").max_height(shown).min_scrolled_height(shown).auto_shrink([false, true]);
        if moved
            && rows.len() > ROWS
            && let Some(i) = at.and_then(|n| rows.iter().position(|row| row.number == n))
        {
            let most = (rows.len() - ROWS) as f32 * row_h;
            area = area.vertical_scroll_offset((i as f32 * row_h - 0.5 * (shown - row_h)).clamp(0.0, most));
        }
        area.show(ui, |ui| {
            let visuals = ui.visuals().clone();
            for row in rows {
                let here = at == Some(row.number);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
                let response = ui.interact(rect, Id::unique(("sim-tool", row.number)), Sense::click());
                let (what, unused) = (name(row), row.lines.is_none());
                response.widget_info(|| {
                    let lead = if here { "tool of the playhead, " } else { "" };
                    let tail = if unused { ", not used by the program" } else { "" };
                    WidgetInfo::labeled(Role::Button, true, format!("{lead}T{} {what}{tail}", row.number))
                });
                if focus == Some(row.number) {
                    // The pop-up of this row closed: the keys go on from here.
                    response.request_focus();
                }
                if response.gained_focus() {
                    // The Tab key can reach a row that is scrolled out of the list.
                    response.scroll_to_me(None);
                }
                let painter = ui.painter_at(rect);
                if response.hovered() {
                    painter.rect_filled(rect, 0.0, look::ribbon(&visuals).hover);
                }
                let top = rect.top() + 0.5 * (row_h - ui.text_style_height(&TextStyle::Body));
                let plain = visuals.text_color();
                if here {
                    // As the line of the playhead in the listing: a mark and a frame.
                    painter.text(pos2(rect.left() + 2.0, top), Align2::LEFT_TOP, ">", font.clone(), plain);
                    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, plain), StrokeKind::Inside);
                }
                if response.has_focus() {
                    painter.rect_stroke(rect.shrink(FOCUS_IN), 0.0, Stroke::new(2.0, plain), StrokeKind::Inside);
                }
                let left = rect.left() + 2.0 + mark_w;
                painter.text(pos2(left, top), Align2::LEFT_TOP, format!("T{}", row.number), font.clone(), plain);
                // What the tool is, and that the program does not use it: on one
                // row, which ends in an ellipsis where the list is too narrow.
                let mut job = LayoutJob::single_section(what, TextFormat::simple(font.clone(), plain));
                if unused {
                    // The weak ink does not read on the ground under the pointer.
                    let dim = if response.hovered() { plain } else { weak(&visuals) };
                    job.append("  not used", 0.0, TextFormat::simple(font.clone(), dim));
                }
                job.wrap = TextWrapping::truncate_at_width((rect.right() - left - number_w - 2.0).max(0.0));
                painter.galley(pos2(left + number_w, top), painter.layout_job(job), plain);
                if response.clicked() {
                    clicked = Some(row.number);
                }
                response.on_hover_text(ABOUT);
            }
        });
    });
    if let Some(number) = clicked {
        view.tool = Some(number);
        view.tool_new = true;
        // The pop-up is over the view: the playhead waits while it is open.
        if let Some(playback) = model.playback_mut() {
            playback.transport.pause();
        }
        ui.ctx().request_repaint();
    }
}
