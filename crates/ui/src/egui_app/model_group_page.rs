//! The properties page for one persistent model group (#4596).
//!
//! Provenance: CamCraft's own document organisation and command surfaces.

use egui::Ui;

use camcraft_app::model_group;

use crate::state::{CommandKind, State};

use super::theme::Tokens;

pub(super) fn page(ui: &mut Ui, state: &mut State, key: String, pal: &Tokens) {
    let Some(entity) = camcraft_app::model::find_by_name(&state.world, &key) else {
        ui.label("The model group is gone from the document.");
        return;
    };
    let Some(definition) = model_group::definition_of(&state.world, &entity) else {
        ui.label("The selected entity is not a model group.");
        return;
    };

    ui.heading(format!("Model Group: {}", definition.label));
    ui.label(format!("Stable key: {key}"));
    if ui.small_button("Rename group").clicked() {
        state
            .pending
            .push_back(CommandKind::BeginModelGroupRename(key.clone()));
    }
    if state
        .model_group_z_preview()
        .is_some_and(|preview| preview.key() == key)
    {
        ui.separator();
        ui.label("Preview: every member lands on the active setup Z=0 plane.");
        let Some(preview) = state.model_group_z_preview() else {
            return;
        };
        for member in preview.members() {
            ui.label(format!(
                "{}: lower Z {:+.6} mm, move Z {:+.6} mm",
                member.name, member.lower_z, member.z_delta
            ));
            if !member.following_stock.is_empty() {
                ui.label(format!(
                    "{} follows stock: {}",
                    member.name,
                    member.following_stock.join(", ")
                ));
            }
            for warning in &member.warnings {
                ui.label(format!("Warning: {warning}"));
            }
        }
        ui.horizontal(|ui| {
            if ui.button("Apply alignment").clicked() {
                state
                    .pending
                    .push_back(CommandKind::ApplyAlignModelGroupToZPlane(key.clone()));
            }
            if ui.button("Cancel alignment").clicked() {
                state
                    .pending
                    .push_back(CommandKind::CancelAlignModelGroupToZPlane);
            }
        });
        ui.label("Escape cancels. The document remains unchanged until Apply.");
    } else if ui.button("Align members to setup Z=0…").clicked() {
        state
            .pending
            .push_back(CommandKind::BeginAlignModelGroupToZPlane(key.clone()));
    }
    if state
        .rename_model_group
        .as_ref()
        .is_some_and(|(rename_key, _)| rename_key == &key)
    {
        ui.label("Edit the group name in the Browser row. Enter applies; Escape cancels.");
    }

    ui.separator();
    ui.label(format!("{} member(s)", definition.members.len()));
    for member in &definition.members {
        ui.horizontal(|ui| {
            ui.label(member);
            let members = definition
                .members
                .iter()
                .filter(|name| *name != member)
                .cloned()
                .collect();
            if ui
                .button("Remove")
                .on_hover_text(format!("Remove {member} from this group"))
                .clicked()
            {
                state.pending.push_back(CommandKind::SetModelGroupMembers {
                    key: key.clone(),
                    members,
                });
            }
        });
    }
    let add = ui.button("Add models…");
    if add.clicked() {
        state.pending.push_back(CommandKind::OpenModelGroupMembers {
            group: key.clone(),
            row: None,
            anchor: Some([add.rect.left(), add.rect.bottom()]),
        });
    }
    ui.add_space(6.0);
    if ui.button("Delete group (keep models)").clicked() {
        state.pending.push_back(CommandKind::DeleteModelGroup(key));
    }
    super::model_group_menu::page_picker(ui, state, pal);
}
