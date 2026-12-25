//! Undoable and UI actions for persistent model groups.
//!
//! Provenance: CamCraft's own Browser command, model-group placement and transform laws.

use camcraft_app::commands::{self, ModelGroupTransformPlan};

use crate::actions;
use crate::state::{ErrorScope, State, UiTarget};

#[derive(Clone, Debug)]
pub enum ModelGroupAction {
    Create {
        label: Option<String>,
        members: Vec<String>,
    },
    Rename {
        key: String,
        label: String,
    },
    SetMembers {
        key: String,
        members: Vec<String>,
    },
    Delete(String),
    BeginRename(String),
    OpenChoice {
        model: String,
        row: usize,
    },
    OpenMembers {
        group: String,
        row: Option<usize>,
        anchor: Option<[f32; 2]>,
    },
    AlignToZPlane(String),
    MoveBy {
        group: ModelGroupTransformPlan,
        axis: usize,
        distance: f64,
    },
    TurnBy {
        group: ModelGroupTransformPlan,
        axis: usize,
        angle_rad: f64,
    },
    ToggleVisibility(String),
}

impl State {
    fn align_model_group_to_z_plane(&mut self, key: &str) {
        crate::move_drag::cancel(self);
        crate::turn_drag::cancel(self);
        match commands::AlignModelGroupToZPlane::new(&self.world, key, None) {
            Ok(command) => {
                let label = command.name().to_owned();
                let count = command.move_count();
                let warnings: Vec<String> = command
                    .members()
                    .iter()
                    .flat_map(|member| member.warnings.iter().cloned())
                    .collect();
                let mut stock: Vec<String> = Vec::new();
                for name in command.members().iter().flat_map(|member| &member.following_stock) {
                    if !stock.contains(name) {
                        stock.push(name.clone());
                    }
                }
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                let warning = (!warnings.is_empty()).then(|| warnings.join("; "));
                let mut done = format!("aligned model group {label}: {count} member(s) at setup Z=0");
                if !stock.is_empty() {
                    done.push_str(&format!("; stock {} moved with it", stock.join(", ")));
                }
                *self.status = super::super::locate_ui::with_warning(done, warning);
                actions::target(self, UiTarget::ModelGroup(key.to_owned()));
            }
            Err(error) => self.refuse(
                ErrorScope::Setup,
                format!("model group not aligned: {error}"),
            ),
        }
    }

    pub(crate) fn run_model_group_action(&mut self, action: ModelGroupAction) {
        match action {
            ModelGroupAction::Create { label, members } => {
                self.dispatch_create_model_group(label, members);
            }
            ModelGroupAction::Rename { key, label } => {
                self.dispatch_rename_model_group(&key, label);
            }
            ModelGroupAction::SetMembers { key, members } => {
                self.dispatch_set_model_group_members(&key, members);
            }
            ModelGroupAction::Delete(key) => self.dispatch_delete_model_group(&key),
            ModelGroupAction::BeginRename(key) => self.begin_model_group_rename(&key),
            ModelGroupAction::OpenChoice { model, row } => {
                self.open_model_group_choice(&model, row);
            }
            ModelGroupAction::OpenMembers { group, row, anchor } => {
                self.open_model_group_members(&group, row, anchor);
            }
            ModelGroupAction::AlignToZPlane(key) => {
                self.align_model_group_to_z_plane(&key);
            }
            ModelGroupAction::MoveBy { group, axis, distance } => {
                self.move_model_group_by(&group, axis, distance);
            }
            ModelGroupAction::TurnBy { group, axis, angle_rad } => {
                self.turn_model_group_by(&group, axis, angle_rad);
            }
            ModelGroupAction::ToggleVisibility(key) => {
                self.toggle_model_group_visibility(&key);
            }
        }
    }
}
