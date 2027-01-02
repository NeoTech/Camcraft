//! The NC listing of the window (#2587): a head with the line of the
//! playhead, then line number, the kind of the worst finding in words, and
//! the line. Only the visible rows are laid out.
//! Provenance: our own listing over egui's virtual scroll area.

use egui::{Align, Align2, Id, Label, Layout, RichText, Role, ScrollArea, Sense, TextStyle, Ui, WidgetInfo, pos2, vec2};

use super::{View, cut, file_of, ink, on_row, scrolled, weak};
use crate::playback::Playback;
use crate::viewer::Model;

/// The most characters shown of one line.
const SHOWN: usize = 500;

/// What the listing is, the line of the playhead, and the file.
fn head(ui: &mut Ui, path: &str, model: &Model, played: Option<usize>) {
    let total = model.lines().len();
    let lines = match played {
        Some(line) => format!("line {line} of {total}"),
        None => format!("{total} lines"),
    };
    let dim = weak(ui.visuals());
    ui.horizontal(|ui| {
        ui.strong("G-code");
        ui.colored_label(dim, lines);
        // The file takes the room that is left, at the right. egui has a
        // text of its own for a name that it cut, the name in full. It comes
        // before each other text, and a screen reader then gets it in the
        // place of the path. The path has the name, so that text is off.
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(RichText::new(file_of(path)).color(dim)).truncate().show_tooltip_when_elided(false)).on_hover_text(path);
        });
    });
    ui.separator();
}

pub(super) fn show(ui: &mut Ui, path: &str, model: &mut Model, view: &mut View) {
    let played = model.playback().and_then(Result::ok).and_then(Playback::line);
    head(ui, path, model, played);
    let font = TextStyle::Monospace.resolve(ui.style());
    let (row_h, char_w) = ui.fonts_mut(|f| (f.row_height(&font), f.glyph_width(&font, '0')));
    let rows = model.lines().len();
    let digits = rows.max(1).to_string().len();
    let mark_x = (digits + 2) as f32 * char_w;
    // The mark column is as wide as the longest mark of this program.
    let code_x = match model.mark_chars() {
        0 => mark_x,
        chars => mark_x + (chars + 2) as f32 * char_w,
    };
    let width = code_x + (model.width().min(SHOWN) + 8) as f32 * char_w;
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut area = ScrollArea::both().id_salt("sim-program").auto_shrink([false, false]);
    if let Some(line) = view.to_line.take() {
        area = scrolled(area, ui, line.saturating_sub(1), rows, row_h);
    }
    area.show_rows(ui, row_h, rows, |ui, range| {
        let visuals = ui.visuals().clone();
        view.lines = range.clone();
        let width = width.max(ui.available_width());
        for i in range {
            let Some(text) = model.lines().get(i) else { break };
            let line = i + 1;
            let mark = model.mark(line);
            let selected = model.selected_line() == Some(line);
            let (rect, _) = ui.allocate_exact_size(vec2(width, row_h), Sense::hover());
            let response = ui.interact(rect, Id::unique(("sim-line", line)), Sense::click());
            let kind = mark.map(|m| m.kind.label().trim_end());
            let code = cut(text, SHOWN);
            let here = played == Some(line);
            response.widget_info(|| {
                let tool = if here { "tool here, " } else { "" };
                let label = format!("{tool}line {line} {} {code}", kind.unwrap_or_default());
                WidgetInfo::selected(Role::Button, true, selected, label)
            });
            if selected {
                ui.painter().rect_filled(rect, 0.0, visuals.selection.bg_fill);
            }
            let paint = |x: f32, text: &str, colour| {
                let colour = on_row(&visuals, selected, colour);
                ui.painter().text(pos2(rect.left() + x, rect.top()), Align2::LEFT_TOP, text, font.clone(), colour);
            };
            paint(0.0, &format!("{line:>digits$}"), weak(&visuals));
            if let (Some(m), Some(kind)) = (mark, kind) {
                paint(mark_x, kind, ink(&visuals, m.kind));
            }
            paint(code_x, &code, visuals.text_color());
            // The move at the playhead: a mark and a frame, not the fill of
            // the selection.
            if here {
                paint(mark_x - 1.5 * char_w, ">", visuals.text_color());
                let ink = on_row(&visuals, selected, visuals.text_color());
                ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, ink), egui::StrokeKind::Inside);
            }
            if response.clicked()
                && let Some(finding) = model.select_line(line)
            {
                view.to_finding = Some(finding);
                ui.ctx().request_repaint();
            }
        }
    });
}
