//! The header row of the plan-B operation page (#5502): the kind's icon,
//! "Operation: {name}" and a more-menu with Rename, Clear toolpath and
//! Delete operation; and the inline rename editor that both pages use.
//! The menu and the icon are chrome, so they are custom paint and raw
//! buttons; every verb queues the command the action bar queued before.
//!
//! Provenance: our own code; no HSMWorks material involved.

use egui::{Align, Label, Layout, RichText, Ui, Vec2};

use camcraft_app::model;
use camcraft_app::schema::Operation;

use crate::shortcut_keys::chord;
use crate::state::{CommandKind, State};

use super::super::colorvision::text_inks;
use super::super::layout::{button, list_row};
use super::super::theme::Tokens;

/// The accessible name and hover of the more-menu button.
pub(crate) const MENU_NAME: &str = "Operation actions";

/// The header row: icon, title, more-menu.
pub(super) fn header(ui: &mut Ui, state: &mut State, target: &str, label: &str, live: Option<&Operation>, pal: &Tokens) {
    let exists = live.is_some();
    let has_path = exists && model::find_by_name(&state.world, target).is_some_and(|e| model::has_toolpath(&state.world, &e));
    let error = text_inks(ui, &state.world).error;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // The button is drawn first, so the title takes the cut.
            let (resp, _) = egui::containers::menu::MenuButton::new("\u{b7}\u{b7}\u{b7}").ui(ui, |ui| {
                if ui.add_enabled(exists, egui::Button::new("Rename")).on_disabled_hover_text("The operation is gone").clicked() {
                    state.rename_draft = Some((target.to_owned(), label.to_owned()));
                }
                let clear_hint = format!("Remove the generated path and keep the operation ({} restores it)", chord("Z"));
                if ui
                    .add_enabled(has_path, egui::Button::new("Clear toolpath"))
                    .on_hover_text(clear_hint)
                    .on_disabled_hover_text("Nothing generated yet - there is no toolpath to clear")
                    .clicked()
                {
                    state.pending.push_back(CommandKind::ClearToolpath(target.to_owned()));
                }
                ui.separator();
                let delete_hint = format!("Delete the operation and its toolpath ({} restores both)", chord("Z"));
                if ui
                    .add_enabled(exists, egui::Button::new(RichText::new("Delete operation").color(error)))
                    .on_hover_text(delete_hint)
                    .on_disabled_hover_text("The operation is gone")
                    .clicked()
                {
                    state.pending.push_back(CommandKind::DeleteOperation(target.to_owned()));
                }
            });
            resp.ctx.accesskit_node_builder(resp.id, |b| b.set_label(MENU_NAME));
            resp.on_hover_text(MENU_NAME);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if let Some(op) = live {
                    kind_icon(ui, op, pal);
                }
                ui.add(Label::new(RichText::new(format!("Operation: {label}")).heading()).truncate());
            });
        });
    });
}

/// The kind's glyph, 16 pt, named and hovered `Type: {kind}`.
fn kind_icon(ui: &mut Ui, op: &Operation, pal: &Tokens) {
    let kind = op.params.kind();
    let name = format!("Type: {kind}");
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    if let Some(set) = super::super::icons::IconSet::from_ctx(ui.ctx())
        && let Some(tex) = set.texture(super::super::op_icons::op_icon(kind))
    {
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, pal.text);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &name));
    resp.on_hover_text(name);
}

/// The inline rename editor: the Name field, Apply name and Cancel. Apply
/// name queues `RenameOperation`; Cancel drops the draft.
pub(super) fn rename_editor(ui: &mut Ui, state: &mut State, target: &str) {
    let mut new_label = None;
    let mut cancel_rename = false;
    if let Some((key, draft)) = state.rename_draft.as_mut() && key == target {
        let name = list_row(ui, "Name");
        let response = ui.text_edit_singleline(draft).labelled_by(name.id);
        ui.horizontal(|ui| {
            if button(ui, super::APPLY_NAME).clicked()
                || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                new_label = Some(draft.clone());
            }
            cancel_rename = button(ui, "Cancel").clicked();
        });
    }
    if let Some(new_label) = new_label {
        state.pending.push_back(CommandKind::RenameOperation { name: target.to_owned(), label: new_label });
        state.rename_draft = None;
    } else if cancel_rename {
        state.rename_draft = None;
    }
}
