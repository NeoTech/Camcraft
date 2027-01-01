//! Which glyph each tool kind wears - in the browser's tool library rows,
//! on the Tool library catalog rows and in the operation page's tool
//! picker (#661 section 4).
//! Provenance: our own mapping; the glyphs are original SVG masters in
//! assets/ui/svg/ (`tool-*`), drawn from each cutter's silhouette.

use camcraft_app::model;
use camcraft_app::tools::{Tool, ToolKind};
use egui::{Image, Ui, Vec2};
use flecs_ecs::prelude::World;

use super::icons::{Icon, IconSet};
use super::layout::CTRL_W;

/// The tool kind's glyph. Exhaustive on purpose: a new `ToolKind` without
/// a glyph stops at the compiler, and the structural test pins that no two
/// kinds share one.
pub(crate) fn tool_icon(kind: ToolKind) -> Icon {
    match kind {
        ToolKind::EndMill => Icon::ToolEndMill,
        ToolKind::BallNose => Icon::ToolBallNose,
        ToolKind::BullNose => Icon::ToolBullNose,
        ToolKind::Drill => Icon::ToolDrill,
        ToolKind::Tap => Icon::ToolTap,
        ToolKind::Bore => Icon::ToolBoringBar,
        ToolKind::Turning => Icon::ToolTurningInsert,
        ToolKind::Groove => Icon::ToolGroovingBlade,
        ToolKind::Thread => Icon::ToolThreadingInsert,
        ToolKind::Form => Icon::ToolForm,
        ToolKind::Taper => Icon::ToolChamferMill,
        ToolKind::Probe => Icon::ToolProbe,
        ToolKind::Torch => Icon::ToolTorch,
        ToolKind::Waterjet => Icon::ToolWaterjet,
        ToolKind::Laser => Icon::ToolLaser,
        ToolKind::Electrode => Icon::ToolElectrode,
        ToolKind::ThreadMill => Icon::ToolThreadMill,
        ToolKind::ThreadMillSingle => Icon::ToolThreadMillSingle,
        ToolKind::Wire => Icon::ToolWire,
        ToolKind::TSlot => Icon::ToolTSlot,
        ToolKind::Keyseat => Icon::ToolKeyseat,
        ToolKind::Dovetail => Icon::ToolDovetail,
        ToolKind::Lollipop => Icon::ToolLollipop,
        ToolKind::FormMill => Icon::ToolFormMill,
        ToolKind::Reamer => Icon::ToolReamer,
        ToolKind::Counterbore => Icon::ToolCounterbore,
        ToolKind::SpotDrill => Icon::ToolSpotDrill,
        ToolKind::CenterDrill => Icon::ToolCenterDrill,
    }
}

/// The glyph of one Tool library catalog row: its kind's glyph (#661
/// section 4). The row's label still names the tool.
pub(crate) fn catalog_row_icon(t: &Tool) -> Icon {
    tool_icon(t.kind)
}

/// The glyph of one picker item: the kind of the document tool it names,
/// or nothing when there is no such tool (the text still names it).
pub(crate) fn picker_item_icon(tool: Option<&Tool>) -> Option<Icon> {
    tool.map(|t| tool_icon(t.kind))
}

/// Paints one glyph at 16 px, tinted with the body ink like the ribbon and
/// the Debug info door; nothing (no space taken) when the icon set is not
/// up - the text beside it still names the tool.
pub(crate) fn glyph(ui: &mut Ui, icon: Icon) {
    let Some(set) = IconSet::from_ctx(ui.ctx()) else { return };
    if let Some(tex) = set.texture(icon) {
        let ink = ui.visuals().text_color();
        ui.add(
            Image::new(tex)
                .fit_to_exact_size(Vec2::splat(16.0))
                .tint(ink)
                .alt_text(tex.name()),
        );
    }
}

/// The glyph of the document tool called `name` (nothing when there is no
/// such tool): the setup's tool list and the operation page's picker show
/// the kind beside the name.
pub(crate) fn named_glyph(ui: &mut Ui, world: &World, name: &str) {
    let tool = model::find_by_name(world, name).and_then(|e| model::tool_of(world, &e));
    if let Some(icon) = picker_item_icon(tool.as_ref()) {
        glyph(ui, icon);
    }
}

/// The tool picker: `combo_owned`'s dropdown with each document tool's
/// glyph in front of its name, in the field too. The items keep their names
/// (the accessible labels are unchanged); the glyph is decoration.
pub(crate) fn tool_combo(ui: &mut Ui, world: &World, id: &str, idx: &mut usize, names: &[String]) {
    let cur: String = names.get((*idx).min(names.len().saturating_sub(1))).cloned().unwrap_or_default();
    let icon_of = |name: &str| picker_item_icon(model::find_by_name(world, name).and_then(|e| model::tool_of(world, &e)).as_ref());
    // The name comes first: where the field has no room for both, there is no glyph.
    let name_w = ui.painter().layout_no_wrap(cur.clone(), egui::TextStyle::Button.resolve(ui.style()), ui.visuals().text_color()).size().x;
    let own = icon_of(&cur).filter(|_| IconSet::from_ctx(ui.ctx()).is_some() && name_w + 72.0 <= ui.available_width());
    // The field keeps the place of its glyph free with spaces.
    let space = ui.painter().layout_no_wrap(" ".repeat(10), egui::TextStyle::Button.resolve(ui.style()), ui.visuals().text_color()).size().x / 10.0;
    let lead = if own.is_some() && space > 0.0 { " ".repeat((20.0 / space).ceil().min(20.0) as usize) } else { String::new() };
    let all: Vec<&str> = names.iter().map(String::as_str).collect();
    let r = super::layout::card_menu(ui, id, (&lead, &cur), &all, CTRL_W, |ui| {
        for (i, n) in names.iter().enumerate() {
            ui.horizontal(|ui| {
                if let Some(icon) = icon_of(n) {
                    glyph(ui, icon);
                }
                ui.selectable_value(idx, i, n.as_str());
            });
        }
    });
    if let Some(icon) = own {
        let at = egui::Rect::from_center_size(egui::pos2(r.rect.left() + 14.0, r.rect.center().y), Vec2::splat(16.0));
        ui.new_child(egui::UiBuilder::new().max_rect(at)).add_enabled_ui(true, |ui| glyph(ui, icon));
    }
    super::layout::name_by_row(ui, r);
}
