//! #4725: staged group Z alignment in the Browser and viewport.
//! Provenance: CamCraft's own structural and interaction tests.

use camcraft_app::commands::{CreateModelGroup, CreateSetup, ImportModel, MoveModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::schema::Location;

use crate::state::{CommandKind, State, TreeMenuTarget, UiTarget};

use super::*;

fn import_box(state: &mut State, name: &str, z: f64) {
    state.history.execute(
        &state.world,
        ImportModel::from_mesh(
            name,
            cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 8.0)),
        ),
    );
    state.history.execute(
        &state.world,
        MoveModel::new(
            &state.world,
            name,
            Location {
                pos: Point3::new(0.0, 0.0, z),
                ..Location::default()
            },
        )
        .expect("place box"),
    );
}

fn group(state: &mut State, label: &str, members: &[&str]) -> String {
    let command = CreateModelGroup::new(
        &state.world,
        Some(label),
        &members
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>(),
    )
    .expect("group");
    let key = command.name().to_owned();
    state.history.execute(&state.world, command);
    key
}

fn z_of(state: &State, name: &str) -> f64 {
    model::find_by_name(&state.world, name)
        .and_then(|entity| model::transform_of(&state.world, &entity))
        .map(|at| at.pos.z)
        .expect("model Z")
}

#[test]
fn group_menu_and_page_expose_staged_alignment() {
    let mut state = State::new();
    import_box(&mut state, "A", 5.0);
    let key = group(&mut state, "Assembly", &["A"]);
    let rows = super::super::fixture_menu::menu_rows(
        &state,
        &TreeMenuTarget::ModelGroup {
            name: key.clone(),
            row: 1,
        },
    );
    assert!(rows.iter().any(|(label, action)| {
        label == "Align members to setup Z=0…"
            && matches!(
                action,
                Some(CommandKind::BeginAlignModelGroupToZPlane(action_key))
                    if action_key == &key
            )
    }));

    let mut harness = shell_harness();
    let harness_key = group(&mut harness.state_mut().state, "Assembly page", &["Block"]);
    crate::actions::target(
        &mut harness.state_mut().state,
        UiTarget::ModelGroup(harness_key),
    );
    harness.run_steps(2);
    let _ = harness.get_by_label("Align members to setup Z=0…");
}

#[test]
fn hidden_members_preview_without_changing_eye_state_then_cancel_cleanly() {
    let mut state = State::new();
    import_box(&mut state, "A", 5.0);
    import_box(&mut state, "B", -2.0);
    let key = group(&mut state, "Assembly", &["A", "B"]);
    state.hidden_models.push("B".to_owned());
    state.toggle_model_group_visibility(&key);
    assert_eq!(super::super::world::collect(&state).parts.len(), 0);
    let before_a = z_of(&state, "A");
    let before_b = z_of(&state, "B");

    state
        .pending
        .push_back(CommandKind::BeginAlignModelGroupToZPlane(key.clone()));
    state.drain_actions();
    assert!(state.model_group_z_preview().is_some());
    assert_eq!(
        state.model_group_z_preview_offset("A"),
        Some([0.0, 0.0, -5.0])
    );
    assert_eq!(
        state.model_group_z_preview_offset("B"),
        Some([0.0, 0.0, 2.0])
    );
    assert_eq!(super::super::world::collect(&state).parts.len(), 2);
    assert_eq!(state.hidden_models, vec!["B".to_owned()]);
    assert_eq!(state.hidden_model_groups, vec![key.clone()]);
    assert!(state.model_hidden_in_view("A"));
    assert!(state.model_hidden_in_view("B"));
    assert_eq!(z_of(&state, "A"), before_a);
    assert_eq!(z_of(&state, "B"), before_b);

    state
        .pending
        .push_back(CommandKind::CancelAlignModelGroupToZPlane);
    state.drain_actions();
    assert!(state.model_group_z_preview().is_none());
    assert_eq!(super::super::world::collect(&state).parts.len(), 0);
    assert_eq!(state.hidden_models, vec!["B".to_owned()]);
    assert_eq!(state.hidden_model_groups, vec![key]);
}

#[test]
fn page_preview_escape_cancel_and_apply_are_no_write_then_one_undo() {
    let mut harness = shell_harness();
    {
        let state = &mut harness.state_mut().state;
        let entity = model::find_by_name(&state.world, "Block").expect("seed Block");
        let before = model::transform_of(&state.world, &entity).unwrap_or_default();
        state.history.execute(
            &state.world,
            MoveModel::new(
                &state.world,
                "Block",
                Location {
                    pos: Point3::new(before.pos.x, before.pos.y, 5.0),
                    rot: before.rot,
                },
            )
            .expect("raise Block"),
        );
        let key = group(state, "Assembly", &["Block"]);
        crate::actions::target(state, UiTarget::ModelGroup(key));
    }
    harness.run_steps(2);
    let done = harness.state().state.history.done_len();
    harness.get_by_label("Align members to setup Z=0…").click();
    harness.run_steps(2);
    assert!(harness.state().state.model_group_z_preview().is_some());
    assert_eq!(z_of(&harness.state().state, "Block"), 5.0);
    assert_eq!(harness.state().state.history.done_len(), done);
    let _ = harness.get_by_label("Apply alignment");
    let _ = harness.get_by_label("Cancel alignment");

    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(harness.state().state.model_group_z_preview().is_none());
    assert_eq!(z_of(&harness.state().state, "Block"), 5.0);
    assert_eq!(harness.state().state.history.done_len(), done);

    harness.get_by_label("Align members to setup Z=0…").click();
    harness.run_steps(2);
    harness.get_by_label("Cancel alignment").click();
    harness.run_steps(2);
    assert_eq!(z_of(&harness.state().state, "Block"), 5.0);
    assert_eq!(harness.state().state.history.done_len(), done);

    harness.get_by_label("Align members to setup Z=0…").click();
    harness.run_steps(2);
    harness.get_by_label("Apply alignment").click();
    harness.run_steps(3);
    assert!(harness.state().state.model_group_z_preview().is_none());
    assert_eq!(z_of(&harness.state().state, "Block"), 0.0);
    assert_eq!(harness.state().state.history.done_len(), done + 1);
    harness
        .state_mut()
        .state
        .pending
        .push_back(CommandKind::Undo);
    harness.run_steps(3);
    assert_eq!(z_of(&harness.state().state, "Block"), 5.0);
}

#[test]
fn setup_group_and_history_changes_clear_a_staged_alignment() {
    let mut state = State::new();
    import_box(&mut state, "A", 5.0);
    let key = group(&mut state, "Assembly", &["A"]);
    state.history.execute(
        &state.world,
        CreateSetup::new(&state.world, Some("Setup1"), None).expect("first setup"),
    );
    state.history.execute(
        &state.world,
        CreateSetup::new(&state.world, Some("Setup2"), None).expect("second setup"),
    );

    state
        .pending
        .push_back(CommandKind::BeginAlignModelGroupToZPlane(key.clone()));
    state.drain_actions();
    assert!(state.model_group_z_preview().is_some());
    state
        .pending
        .push_back(CommandKind::ActivateSetup(Some("Setup1".to_owned())));
    state.drain_actions();
    assert!(state.model_group_z_preview().is_none());

    state
        .pending
        .push_back(CommandKind::BeginAlignModelGroupToZPlane(key.clone()));
    state.drain_actions();
    state.pending.push_back(CommandKind::RenameModelGroup {
        key: key.clone(),
        label: "Renamed".to_owned(),
    });
    state.drain_actions();
    assert!(state.model_group_z_preview().is_none());

    state
        .pending
        .push_back(CommandKind::BeginAlignModelGroupToZPlane(key));
    state.drain_actions();
    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    assert!(state.model_group_z_preview().is_none());
    state
        .pending
        .push_back(CommandKind::BeginAlignModelGroupToZPlane("ModelGroup1".to_owned()));
    state.drain_actions();
    state.pending.push_back(CommandKind::Redo);
    state.drain_actions();
    assert!(state.model_group_z_preview().is_none());
}
