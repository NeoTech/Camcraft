//! Browser row glyph paint policy and badge composition (#6646).
//! Provenance: CamCraft's shared icon paint path.

use egui::{Rect, Ui, pos2, vec2};

use super::super::icons::icon_badge_layout::{BADGE_EDGE, BADGE_START};
use super::super::icons::{IconPaint, IconSet};
use super::super::tree_rows::Row;

/// The kit row's own ink: selection, dim, or body text.
pub(in crate::egui_app) fn ink(ctx: &egui::Context, selected: bool, dim: bool) -> egui::Color32 {
    let tokens = solidcraft_theme::Tokens::get();
    if selected {
        solidcraft_theme::TabAccent::current(ctx).ink
    } else if dim {
        tokens.text_dim
    } else {
        tokens.text
    }
}

/// CamCraft's 16 px row glyph and optional 9 px state badge.
pub(super) fn paint(
    ui: &mut Ui,
    icons: Option<&IconSet>,
    row: &Row,
    label: Option<Rect>,
    rect: Rect,
    ink: Option<egui::Color32>,
) {
    let (Some(icon), Some(label), Some(ink)) = (row.icon, label, ink) else {
        return;
    };
    let badge = row.state.as_ref().and_then(|state| state.badge);
    let paint = IconPaint::choose(!row.hidden && !row.selected, ink);
    let Some(glyph) = icons.and_then(|set| set.paint(ui.ctx(), icon, 16.0, paint, badge.is_some()))
    else {
        return;
    };
    let at = Rect::from_min_size(
        pos2(label.left() - 21.0, rect.center().y - 8.0),
        vec2(16.0, 16.0),
    );
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    painter.image(glyph.texture.id(), at, uv, glyph.tint);
    if let Some(icon) = badge
        && let Some(glyph) = icons.and_then(|set| set.paint(ui.ctx(), icon, 9.0, paint, false))
    {
        let at = Rect::from_min_size(
            at.min + vec2(BADGE_START as f32, BADGE_START as f32),
            vec2(BADGE_EDGE as f32, BADGE_EDGE as f32),
        );
        painter.image(glyph.texture.id(), at, uv, glyph.tint);
    }
}
