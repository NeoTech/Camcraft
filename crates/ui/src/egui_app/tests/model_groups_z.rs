//! #4725: immediate group Z alignment in the Browser and viewport.
//! Provenance: CamCraft's own structural and interaction tests.

use camcraft_app::commands::{CreateModelGroup, ImportModel, MoveModel, SetStock};
use camcraft_app::geometry::{Point3, cube, quat_from_axis_angle};
use camcraft_app::model;
use camcraft_app::schema::{Location, STOCK_NAME};
use camcraft_app::stock::StockShape;

use crate::state::{CommandKind, ModelGroupAction, State, TreeMenuTarget, UiTarget};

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
fn group_menu_and_page_expose_immediate_alignment_without_dialog_text() {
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
        label == "Align members to setup Z=0"
            && matches!(
                action,
                Some(CommandKind::ModelGroup(ModelGroupAction::AlignToZPlane(action_key)))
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
    let _ = harness.get_by_label("Align members to setup Z=0");
}

#[test]
fn menu_action_aligns_all_members_once_and_preserves_hidden_eye_state() {
    let mut state = State::new();
    import_box(&mut state, "A", 5.0);
    import_box(&mut state, "B", -2.0);
    let key = group(&mut state, "Assembly", &["A", "B"]);
    state.hidden_models.push("B".to_owned());
    state.toggle_model_group_visibility(&key);
    assert_eq!(super::super::world::collect(&state).parts.len(), 0);
    let before_a = z_of(&state, "A");
    let before_b = z_of(&state, "B");
    let before_history = state.history.done_len();

    let command = super::super::fixture_menu::menu_rows(
        &state,
        &TreeMenuTarget::ModelGroup {
            name: key.clone(),
            row: 1,
        },
    )
    .into_iter()
    .find(|(label, _)| label == "Align members to setup Z=0")
    .and_then(|(_, command)| command)
    .expect("align group menu action");
    assert!(matches!(
        &command,
        CommandKind::ModelGroup(ModelGroupAction::AlignToZPlane(action_key)) if action_key == &key
    ));
    state.pending.push_back(command);
    state.drain_actions();
    assert_eq!(z_of(&state, "A"), 0.0);
    assert_eq!(z_of(&state, "B"), 0.0);
    assert_eq!(state.history.done_len(), before_history + 1);
    assert_eq!(super::super::world::collect(&state).parts.len(), 0);
    assert_eq!(state.hidden_models, vec!["B".to_owned()]);
    assert_eq!(state.model_groups.hidden_model_groups, vec![key.clone()]);
    assert!(state.model_hidden_in_view("A"));
    assert!(state.model_hidden_in_view("B"));
    assert!(state.status.contains("aligned model group Assembly: 2 member(s)"));

    assert!(state.history.undo(&state.world));
    assert_eq!(z_of(&state, "A"), before_a);
    assert_eq!(z_of(&state, "B"), before_b);
}

#[test]
fn the_status_names_the_stock_that_moved_with_its_member() {
    let mut state = State::new();
    import_box(&mut state, "A", 5.0);
    let key = group(&mut state, "Assembly", &["A"]);
    let align = || CommandKind::ModelGroup(ModelGroupAction::AlignToZPlane(key.clone()));
    state.pending.push_back(align());
    state.drain_actions();
    assert!(!state.status.contains("moved with it"), "no stock: {}", state.status);

    assert!(state.history.undo(&state.world));
    let shape = StockShape::FromModel { source: "A".to_owned() };
    let stock = SetStock::new(&state.world, shape, Location::default()).expect("stock from A");
    state.history.execute(&state.world, stock);
    state.pending.push_back(align());
    state.drain_actions();
    assert!(state.status.contains(&format!("; stock {STOCK_NAME} moved with it")), "{}", state.status);
}

#[test]
fn page_action_is_immediate_stable_and_undoable() {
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
    harness.get_by_label("Align members to setup Z=0").click();
    harness.run_steps(3);
    assert_eq!(z_of(&harness.state().state, "Block"), 0.0);
    assert_eq!(harness.state().state.history.done_len(), done + 1);

    harness.run_steps(3);
    assert_eq!(z_of(&harness.state().state, "Block"), 0.0);
    assert_eq!(harness.state().state.history.done_len(), done + 1);
    harness.input_mut().events.push(egui::Event::PointerGone);
    harness.run_steps(2);
    assert_eq!(z_of(&harness.state().state, "Block"), 0.0);
    assert_eq!(harness.state().state.history.done_len(), done + 1);
    harness
        .input_mut()
        .events
        .push(egui::Event::WindowFocused(false));
    harness.run_steps(2);
    assert_eq!(z_of(&harness.state().state, "Block"), 0.0);
    assert_eq!(harness.state().state.history.done_len(), done + 1);
    harness
        .input_mut()
        .events
        .push(egui::Event::WindowFocused(true));
    harness.run_steps(2);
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
fn invalid_member_refuses_before_ui_history_or_world_changes() {
    let mut state = State::new();
    import_box(&mut state, "A", 5.0);
    import_box(&mut state, "B", 9.0);
    let entity_b = model::find_by_name(&state.world, "B").expect("B");
    let before_b = model::transform_of(&state.world, &entity_b).expect("B transform");
    state.history.execute(
        &state.world,
        MoveModel::new(
            &state.world,
            "B",
            Location {
                rot: quat_from_axis_angle(0, 0.5_f64.to_radians()),
                ..before_b
            },
        )
        .expect("tilt B"),
    );
    let key = group(&mut state, "Assembly", &["A", "B"]);
    let entity_a = model::find_by_name(&state.world, "A").expect("A");
    let before_a = model::transform_of(&state.world, &entity_a).expect("A transform");
    let tilted_b = model::transform_of(&state.world, &entity_b).expect("tilted B transform");
    let before_history = state.history.done_len();
    let before_doc = state.doc_version;

    state
        .pending
        .push_back(CommandKind::ModelGroup(ModelGroupAction::AlignToZPlane(key)));
    state.drain_actions();
    assert_eq!(state.history.done_len(), before_history);
    assert_eq!(state.doc_version, before_doc);
    assert_eq!(
        model::transform_of(&state.world, &entity_a).expect("A transform"),
        before_a
    );
    assert_eq!(
        model::transform_of(&state.world, &entity_b).expect("tilted B transform"),
        tilted_b
    );
    assert!(state.status.contains("B"), "{}", state.status);
    assert!(state.status.contains("support face"), "{}", state.status);
}
