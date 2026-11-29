//! View state and command dispatch for persistent model groups (#4596).
//!
//! Provenance: CamCraft's own Browser grouping and undoable command law.

use std::collections::HashSet;

use camcraft_app::{commands, model_group};

use crate::actions;
use crate::egui_app::browser_tree::BrowserSection;
use crate::state::{ErrorScope, LayoutRequest, Panel, State, TreeMenuTarget, UiTarget};

/// Draft for one of the Browser's model-group choosers.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelGroupPicker {
    /// Pick a target group for one ordinary model.
    ChooseGroup { model: String, row: usize },
    /// Edit the complete ordered member list of one group.
    Members {
        group: String,
        row: Option<usize>,
        anchor: Option<[f32; 2]>,
        members: Vec<String>,
    },
}

impl State {
    #[must_use]
    pub(crate) fn model_group_expanded(&self, key: &str) -> bool {
        self.expanded_model_groups.iter().any(|name| name == key)
    }

    pub(crate) fn toggle_model_group_expanded(&mut self, key: &str) {
        Self::toggle_visibility(&mut self.expanded_model_groups, key);
    }

    /// Hide state for one model, including its group's eye. The individual
    /// eye list is never changed when the group eye changes.
    #[must_use]
    pub(crate) fn model_hidden_in_view(&self, name: &str) -> bool {
        self.hidden_models.iter().any(|hidden| hidden == name)
            || self.hidden_model_group_members.contains(name)
    }

    pub(crate) fn begin_model_group_rename(&mut self, key: &str) {
        let Some(label) = model_group::group_label(&self.world, key) else {
            self.model_group_picker = None;
            return;
        };
        self.browser_expanded[BrowserSection::Models.index()] = true;
        self.layout_request = Some(LayoutRequest::Show(Panel::Browser));
        self.rename_model_group = Some((key.to_owned(), label));
        self.select_all_model_group_name = true;
        self.model_group_picker = None;
        self.pending
            .push_back(crate::state::CommandKind::Select(Some(key.to_owned())));
    }

    pub(crate) fn open_model_group_choice(&mut self, model: &str, row: usize) {
        if !model_group::groupable_model(&self.world, model) {
            return;
        }
        self.rename_model_group = None;
        self.select_all_model_group_name = false;
        self.model_group_picker = Some(ModelGroupPicker::ChooseGroup {
            model: model.to_owned(),
            row,
        });
    }

    pub(crate) fn open_model_group_members(
        &mut self,
        group: &str,
        row: Option<usize>,
        anchor: Option<[f32; 2]>,
    ) {
        let Some(members) = model_group::group_members(&self.world, group) else {
            self.model_group_picker = None;
            return;
        };
        self.rename_model_group = None;
        self.select_all_model_group_name = false;
        self.model_group_picker = Some(ModelGroupPicker::Members {
            group: group.to_owned(),
            row,
            anchor,
            members,
        });
    }

    pub(crate) fn toggle_model_group_visibility(&mut self, key: &str) {
        if camcraft_app::model::find_by_name(&self.world, key)
            .is_some_and(|entity| model_group::is_group(&self.world, &entity))
        {
            Self::toggle_visibility(&mut self.hidden_model_groups, key);
            self.rebuild_hidden_model_members();
        }
    }

    /// The staged command that supplies each member's setup-frame preview.
    #[must_use]
    pub(crate) fn model_group_z_preview(&self) -> Option<&commands::AlignModelGroupToZPlane> {
        self.model_group_z_preview.as_ref()
    }

    /// The no-write setup-frame offset for one member, when staged.
    #[must_use]
    pub(crate) fn model_group_z_preview_offset(&self, name: &str) -> Option<[f64; 3]> {
        self.model_group_z_preview
            .as_ref()?
            .members()
            .iter()
            .find(|member| member.name == name)
            .map(commands::ModelGroupZPlaneMember::preview_offset)
    }

    /// Drop a staged group alignment. This changes view state only.
    pub(crate) fn clear_model_group_z_preview(&mut self) {
        self.model_group_z_preview = None;
    }

    pub(crate) fn begin_align_model_group_to_z_plane(&mut self, key: &str) {
        self.clear_model_group_z_preview();
        crate::move_drag::cancel(self);
        crate::turn_drag::cancel(self);
        match commands::AlignModelGroupToZPlane::new(&self.world, key, None) {
            Ok(command) => {
                self.model_group_z_preview = Some(command);
                self.status = "model group Z alignment preview - Apply commits or Cancel keeps the document unchanged"
                    .to_owned();
                actions::target(self, UiTarget::ModelGroup(key.to_owned()));
            }
            Err(error) => self.refuse(
                ErrorScope::Setup,
                format!("model group not aligned: {error}"),
            ),
        }
    }

    pub(crate) fn apply_align_model_group_to_z_plane(&mut self, key: &str) {
        let matches = self
            .model_group_z_preview
            .as_ref()
            .is_some_and(|preview| preview.key() == key);
        if !matches {
            self.refuse(
                ErrorScope::Setup,
                "model group alignment not applied: the preview is no longer current".to_owned(),
            );
            return;
        }
        let Some(command) = self.model_group_z_preview.take() else {
            return;
        };
        let label = command.name().to_owned();
        let count = command.move_count();
        let warnings: Vec<String> = command
            .members()
            .iter()
            .flat_map(|member| member.warnings.iter().cloned())
            .collect();
        self.history.execute(&self.world, command);
        self.doc_version = self.doc_version.wrapping_add(1);
        let warning = (!warnings.is_empty()).then(|| warnings.join("; "));
        self.status = super::locate_ui::with_warning(
            format!("aligned model group {label}: {count} member(s) at setup Z=0"),
            warning,
        );
    }

    /// Cancel through a UI command or Escape. Returns whether a preview
    /// existed, so shell tests can assert that Escape consumed it.
    pub(crate) fn cancel_align_model_group_to_z_plane(&mut self, announce: bool) -> bool {
        let had = self.model_group_z_preview.take().is_some();
        if had && announce {
            self.status = "cancelled model group Z alignment - document unchanged".to_owned();
        }
        had
    }

    fn rebuild_hidden_model_members(&mut self) {
        if self.hidden_model_groups.is_empty() {
            self.hidden_model_group_members.clear();
            return;
        }
        let hidden: HashSet<String> = self.hidden_model_groups.iter().cloned().collect();
        self.hidden_model_group_members = model_group::groups(&self.world)
            .into_iter()
            .filter(|(key, _)| hidden.contains(key.as_str()))
            .flat_map(|(_, definition)| definition.members)
            .collect();
    }

    /// Reconcile group-keyed view state with the current document. Keep a
    /// key's state only while that group still exists; a recreated key gets
    /// no view state from the group that used it before.
    pub(crate) fn reconcile_model_group_view(&mut self) {
        let groups = model_group::groups(&self.world);
        let keys: HashSet<String> = groups.iter().map(|(key, _)| key.clone()).collect();
        self.expanded_model_groups
            .retain(|key| keys.contains(key.as_str()));
        self.hidden_model_groups
            .retain(|key| keys.contains(key.as_str()));

        if self
            .rename_model_group
            .as_ref()
            .is_some_and(|(key, _)| !keys.contains(key.as_str()))
        {
            self.rename_model_group = None;
            self.select_all_model_group_name = false;
        }
        if self.rename_model_group.is_none() {
            self.select_all_model_group_name = false;
        }
        let picker_exists = self
            .model_group_picker
            .as_ref()
            .is_none_or(|picker| match picker {
                ModelGroupPicker::ChooseGroup { model, .. } => {
                    model_group::groupable_model(&self.world, model)
                }
                ModelGroupPicker::Members { group, .. } => keys.contains(group.as_str()),
            });
        if !picker_exists {
            self.model_group_picker = None;
        }
        if matches!(
            &self.ui_target,
            UiTarget::ModelGroup(key) if !keys.contains(key.as_str())
        ) {
            self.ui_target = UiTarget::None;
        }
        if matches!(
            &self.tree_menu,
            Some(TreeMenuTarget::ModelGroup { name, .. }) if !keys.contains(name.as_str())
        ) {
            self.tree_menu = None;
        }

        let hidden: HashSet<String> = self.hidden_model_groups.iter().cloned().collect();
        self.hidden_model_group_members = groups
            .into_iter()
            .filter(|(key, _)| hidden.contains(key.as_str()))
            .flat_map(|(_, definition)| definition.members)
            .collect();
        self.model_group_view_synced_doc = Some(self.doc_version);
    }

    pub(crate) fn sync_model_group_view(&mut self) {
        if self.model_group_view_synced_doc != Some(self.doc_version) {
            self.clear_model_group_z_preview();
            self.reconcile_model_group_view();
        }
    }

    pub(crate) fn note_external_model_group_change(&mut self) {
        self.clear_model_group_z_preview();
        self.rename_model_group = None;
        self.select_all_model_group_name = false;
        self.model_group_picker = None;
        self.reconcile_model_group_view();
    }

    fn forget_model_group_view_key(&mut self, key: &str) {
        self.expanded_model_groups.retain(|name| name != key);
        self.hidden_model_groups.retain(|name| name != key);
        if self
            .rename_model_group
            .as_ref()
            .is_some_and(|(name, _)| name == key)
        {
            self.rename_model_group = None;
            self.select_all_model_group_name = false;
        }
        if matches!(
            &self.model_group_picker,
            Some(ModelGroupPicker::Members { group, .. }) if group == key
        ) {
            self.model_group_picker = None;
        }
        if matches!(&self.ui_target, UiTarget::ModelGroup(name) if name == key) {
            self.ui_target = UiTarget::None;
        }
        if matches!(
            &self.tree_menu,
            Some(TreeMenuTarget::ModelGroup { name, .. }) if name == key
        ) {
            self.tree_menu = None;
        }
        self.rebuild_hidden_model_members();
    }

    pub(crate) fn dispatch_create_model_group(
        &mut self,
        label: Option<String>,
        members: Vec<String>,
    ) {
        match commands::CreateModelGroup::new(&self.world, label.as_deref(), &members) {
            Ok(command) => {
                let key = command.name().to_owned();
                self.forget_model_group_view_key(&key);
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                if !self.model_group_expanded(&key) {
                    self.expanded_model_groups.push(key.clone());
                }
                actions::target(self, UiTarget::ModelGroup(key.clone()));
                self.begin_model_group_rename(&key);
                self.select_all_model_group_name = true;
                let label = model_group::group_label(&self.world, &key).unwrap_or(key.clone());
                self.status = format!("created model group {label}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("model group not created: {err}")),
        }
    }

    pub(crate) fn dispatch_rename_model_group(&mut self, key: &str, label: String) {
        match commands::RenameModelGroup::new(&self.world, key, &label) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                self.rename_model_group = None;
                self.select_all_model_group_name = false;
                self.status = format!("renamed model group to {label}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("model group not renamed: {err}")),
        }
    }

    pub(crate) fn dispatch_set_model_group_members(&mut self, key: &str, members: Vec<String>) {
        match commands::SetModelGroupMembers::new(&self.world, key, &members) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                self.model_group_picker = None;
                let label =
                    model_group::group_label(&self.world, key).unwrap_or_else(|| key.to_owned());
                self.status = format!("updated model group {label}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("model group not changed: {err}")),
        }
    }

    pub(crate) fn dispatch_delete_model_group(&mut self, key: &str) {
        match commands::DeleteModelGroup::new(&self.world, key) {
            Ok(command) => {
                let label =
                    model_group::group_label(&self.world, key).unwrap_or_else(|| key.to_owned());
                self.history.execute(&self.world, command);
                self.doc_version = self.doc_version.wrapping_add(1);
                self.forget_model_group_view_key(key);
                self.status = format!("deleted model group {label} - kept its models");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("model group not deleted: {err}")),
        }
    }

    pub(crate) fn reset_model_group_view(&mut self) {
        self.clear_model_group_z_preview();
        self.expanded_model_groups.clear();
        self.hidden_model_groups.clear();
        self.rename_model_group = None;
        self.select_all_model_group_name = false;
        self.model_group_picker = None;
        if matches!(&self.ui_target, UiTarget::ModelGroup(_)) {
            self.ui_target = UiTarget::None;
        }
        if matches!(&self.tree_menu, Some(TreeMenuTarget::ModelGroup { .. })) {
            self.tree_menu = None;
        }
        self.hidden_model_group_members.clear();
        self.model_group_view_synced_doc = None;
    }
}
