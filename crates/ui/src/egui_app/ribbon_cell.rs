//! One painted ribbon cell (moved out of painted.rs for #2752): the glyph
//! over its label, a state fill behind both, and the click target.
//! Provenance: our own port of ribbon.rs's cell (our code), egui sources.

use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, FontId, Galley, Pos2, Rect, Response, Sense, Shape, TextureHandle, TextFormat, Ui, Vec2};

use super::contrast;
use super::painted::UV_FULL;
use super::theme::{Tokens, clamp};

/// Clear space between the label and the edge of the cell box.
const LABEL_PAD: f32 = 1.0;
/// Clear space that the cell box keeps above the group caption row.
const CAPTION_CLEAR: f32 = 2.0;

/// The box that a cell fills and hit-tests (#2752). The layout gives the
/// cell `rect` (`Tokens::cell_h` tall), but the label sits under a glyph
/// of `glyph_px`. A theme with a large glyph puts the label partly below
/// `rect`: the fill then covered only part of the label. The box extends
/// down to the label bottom, and never into the caption row.
#[must_use]
pub(super) fn cell_box(rect: Rect, label_bottom: f32, pal: &Tokens) -> Rect {
    let floor = rect.bottom() + (pal.ribbon_caption_gap - CAPTION_CLEAR).max(0.0);
    let bottom = (label_bottom + LABEL_PAD).clamp(rect.bottom(), floor);
    Rect::from_min_max(rect.min, Pos2::new(rect.right(), bottom))
}

/// The room a cell label may take past its cell: the ribbon's gap between
/// two cells, half on each side.
const CAPTION_BLEED: f32 = super::panes::RIBBON_GAP;

/// One painted ribbon cell: the bundled glyph centred over a short
/// caption, a fill by state, dimmed ink when disabled (a disabled cell
/// stays hoverable and greys, it never vanishes). The label row sits at
/// `icon + 2` below the cell top WHETHER OR NOT a texture is available:
/// headless frames lay out exactly like GPU frames (the M1.4.2 icon law).
/// A filled cell paints its glyph AND its label in the fill's on-fill ink,
/// so the two never disagree on one fill (#2752).
#[allow(clippy::too_many_arguments)] // flat paint args, same shape as push_row
pub fn cell(
    ui: &mut Ui,
    id: egui::Id,
    rect: Rect,
    label: &str,
    pal: &Tokens,
    enabled: bool,
    toggled: bool,
    icon: Option<&TextureHandle>,
) -> Response {
    // The label shrinks to fit its cell (down to the theme's font_label_min)
    // so a short word reads whole at the narrow 1280 px cell (#948); only a
    // label that still does not fit at the floor truncates with an
    // ellipsis. Its ink is the placeholder: the fill decides it below.
    // #4498: a centred label may reach 1 px past each side of its cell
    // (the 2 px margin less CAPTION_BLEED, the ribbon gap), so two
    // neighbours' labels stay at least 2 px apart; "Generate" then reads
    // whole at the 1280 px floor.
    let max_w = (rect.width() - 2.0 + CAPTION_BLEED).max(0.0);
    let start_px = clamp::range(pal.font_label, clamp::FONT);
    let min_px = clamp::range(pal.font_label_min, clamp::FONT).min(start_px);
    let galley = fit_label(ui, label, start_px, min_px, max_w, Color32::PLACEHOLDER);
    // #5500: the glyph and its label stand in the cell box with a third of
    // its spare height above them (the revD button), two thirds kept clear
    // over the group name; a box shorter than both keeps them at its top.
    let lift = ((rect.height() - pal.glyph_px - 2.0 - galley.size().y) / 3.0).floor().max(0.0);
    let glyph_top = rect.top() + lift;
    let label_top = glyph_top + pal.glyph_px + 2.0;
    let bx = cell_box(rect, label_top + galley.size().y, pal);
    let resp = ui.interact(bx, id, Sense::click_and_drag());
    let bg = if !enabled {
        None
    } else if resp.clicked() || resp.is_pointer_button_down_on() {
        Some(pal.accent)
    } else if toggled {
        Some(pal.selection_bg)
    } else if resp.hovered() {
        Some(pal.field_hover)
    } else {
        None
    };
    let painter = ui.painter();
    if let Some(bg) = bg {
        painter.add(Shape::rect_filled(bx, pal.radius_widget, bg));
    }
    // #5500, revD: a toggled cell wears the accent rim on its tint.
    if enabled && toggled && bg == Some(pal.selection_bg) {
        painter.rect_stroke(bx, pal.radius_widget, egui::Stroke::new(1.0, pal.selection_stroke), egui::StrokeKind::Inside);
    }
    if let Some(tex) = icon {
        // The line art rides the theme's on-fill ink, not a hand-typed
        // white (M6.1 D). The enabled/disabled rule rides the alpha
        // (imgui's x1.0 / x0.45), on the chosen hue.
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + (rect.width() - pal.glyph_px) * 0.5, glyph_top),
            Vec2::splat(pal.glyph_px),
        );
        // A filled cell wears the on-fill ink; a plain glyph wears the
        // theme's own ribbon ink (a token, #2021).
        let ink = bg.map_or(pal.ribbon_ink, contrast::on_fill);
        let tint = if enabled { ink } else { Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 115) };
        painter.image(tex.id(), r, UV_FULL, tint);
    }
    let ink = match bg {
        Some(fill) => contrast::on_fill(fill),
        None if enabled => pal.text,
        None => pal.text_faint,
    };
    painter.galley(Pos2::new(rect.center().x - galley.size().x * 0.5, label_top), galley, ink);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, toggled, label));
    resp
}

/// Lay `label` out on one line at `start_px` (all ribbon cell labels
/// share one font size), truncating with an ellipsis if it exceeds `max_w`.
fn fit_label(ui: &Ui, label: &str, start_px: f32, _min_px: f32, max_w: f32, ink: Color32) -> std::sync::Arc<Galley> {
    let mut job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(max_w),
        ..LayoutJob::default()
    };
    job.append(label, 0.0, TextFormat::simple(FontId::proportional(start_px), ink));
    ui.painter().layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::test_harness::Harness;

    #[test]
    fn ribbon_cell_labels_use_one_font_size_even_at_narrow_width() {
        let pal = crate::egui_app::theme::current();
        let start_px = clamp::range(pal.font_label, clamp::FONT);
        let min_px = clamp::range(pal.font_label_min, clamp::FONT).min(start_px);
        let narrow_w = (40.0 - 2.0 + CAPTION_BLEED).max(0.0);
        let mut h = Harness::new_ui(move |ui| {
            let gen_g = fit_label(ui, "Generate", start_px, min_px, narrow_w, Color32::PLACEHOLDER);
            let save_g = fit_label(ui, "Save", start_px, min_px, narrow_w, Color32::PLACEHOLDER);
            let gen_px = gen_g.job.sections[0].format.font_id.size;
            let save_px = save_g.job.sections[0].format.font_id.size;
            assert!(
                (gen_px - save_px).abs() < 1e-4,
                "Generate ({gen_px}) and Save ({save_px}) must use one font size"
            );
            assert!(
                (gen_px - start_px).abs() < 1e-4,
                "expected pal.font_label ({start_px}), got {gen_px}"
            );
        });
        h.run();
    }
}
