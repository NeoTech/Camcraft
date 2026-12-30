//! Gate map: ui::path_overlay and ui::setup_display.
//! Provenance: CamCraft's path visibility and program-order rules.

use std::sync::Arc;
use camcraft_app::commands::{ActivateSetup, CreateSetup, SelectEntity};
use camcraft_app::model;
use super::{Entity, State, shown_paths};

const OP: &str = "Contour1";

fn document() -> (State, Entity) {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.show_all_paths = false;
    let e = model::find_by_name(&state.world, OP).expect("generated operation");
    (state, e)
}

// Each change below requires exactly one new list, even when both the
// overlay and the viewport key ask for it in the same frame.
fn shown(state: &State, expected: &[Entity]) {
    let (paths, costs) = crate::frame_cost::record(|| {
        let paths = shown_paths(state);
        assert!(Arc::ptr_eq(&paths, &shown_paths(state)));
        paths
    });
    let count: u32 = costs.iter().filter(|c| c.name == "view/paths.build").map(|c| c.count).sum();
    assert_eq!(count, 1);
    assert_eq!(paths.as_slice(), expected);
    assert!(Arc::ptr_eq(&paths, &shown_paths(state)));
}

#[test]
fn the_selection_itself_can_change_without_the_window_counter_moving() {
    let (mut state, e) = document();
    let version = state.selection_version;
    shown(&state, &[e]);
    state.selection.clear();
    shown(&state, &[]);
    assert!(SelectEntity::new(Some(OP)).add_to(&state.world, &mut state.selection));
    shown(&state, &[e]);
    assert_eq!(state.selection_version, version);
}

#[test]
fn show_all_includes_unselected_operations() {
    let (mut state, e) = document();
    state.selection.clear();
    shown(&state, &[]);
    state.show_all_paths = true;
    shown(&state, &[e]);
}

#[test]
fn restoring_paths_during_a_generated_run_clears_the_temporary_filter() {
    use crate::play_inspect::Paths;
    let (mut state, e) = document();
    state.sim = Some(crate::state::Sim::new());
    for prior in [false, true] {
        for filter in [Paths::Hidden, Paths::Current, Paths::Move] {
            state.selection.clear();
            state.show_all_paths = prior;
            state.inspect.paths = filter;
            shown(&state, &[]);
            assert!(!state.all_toolpaths_shown());
            state.toggle_all_toolpaths();
            shown(&state, &[e]);
            assert!(state.all_toolpaths_shown());
            assert_eq!(state.inspect.paths, Paths::Normal);
            state.toggle_all_toolpaths();
            shown(&state, &[]);
        }
    }
}

#[test]
fn isolated_move_respects_setup_operation_eyes_and_script_replacement() {
    use crate::path_overlay::{shown_move_kinds, toolpath_overlay};
    use crate::play_setup::{seen, tests::turned_job};
    let mut st = turned_job();
    st.inspect.paths = crate::play_inspect::Paths::Move;
    st.sim = Some(crate::state::Sim::new());
    let sc = crate::egui_app::shell::cached_script(&mut st);
    let i = sc.segs.iter().position(|s| s.op == 0 && s.pl > 0.).unwrap();
    st.sim.as_mut().unwrap().t = sc.cum[i] - sc.segs[i].pl * 0.5;
    let check = |st: &State, on| {
        let out = toolpath_overlay(st);
        assert_eq!(!out.lines.is_empty(), on);
        assert_eq!(shown_move_kinds(st).len(), usize::from(on));
        assert!(out.arrows.is_empty() && out.marks.is_empty());
    };
    check(&st, false);
    seen(&st, || check(&st, true));
    st.hidden_paths.push("Face1".into());
    seen(&st, || check(&st, false));
    st.hidden_paths.clear();
    seen(&st, || check(&st, true));
    st.doc_version += 1;
    seen(&st, || check(&st, false));
}

#[test]
fn current_follows_the_playing_setup_and_both_eyes_then_restores_browser_selection() {
    use crate::path_overlay::{shown_move_kinds, toolpath_overlay};
    use crate::play_inspect::Paths;
    use crate::play_setup::{seen, tests::turned_job};

    let mut state = turned_job();
    let first = model::find_by_name(&state.world, "Face1").expect("first");
    let second = model::find_by_name(&state.world, "Face2").expect("second");
    state.show_all_paths = false;
    state.selection.clear();
    assert!(SelectEntity::new(Some("Face2")).add_to(&state.world, &mut state.selection));
    state.sim = Some(crate::state::Sim::new());
    let sc = crate::egui_app::shell::cached_script(&mut state);
    state.inspect.paths = Paths::Current;
    shown(&state, &[]); // User's active Setup2 hides Setup1.
    check_gate(&state, true, 1);
    seen(&state, || shown(&state, &[first]));
    seen(&state, || check_gate(&state, true, 0));
    let a = seen(&state, || {
        assert!(!toolpath_overlay(&state).lines.is_empty());
        assert!(!shown_move_kinds(&state).is_empty());
        shown_paths(&state)
    });
    let builds = state.frame_cache.paths.line_builds();
    let first_end = camcraft_app::sim::OpStarts::of(&sc).as_slice()[1].1;
    state.sim.as_mut().expect("play").t = first_end * 0.5;
    seen(&state, || {
        assert!(Arc::ptr_eq(&a, &shown_paths(&state)));
        assert!(!toolpath_overlay(&state).lines.is_empty());
        assert_eq!(state.frame_cache.paths.line_builds(), builds);
    });
    state.shown_setups.push("Setup1".into());
    state.show_all_paths = true;
    state.sim.as_mut().expect("play").t = sc.total;
    seen(&state, || shown(&state, &[second]));
    state.hidden_paths.push("Face2".into());
    shown(&state, &[]);
    assert!(shown_move_kinds(&state).is_empty());
    state.hidden_paths.clear();
    state.inspect.paths = Paths::Normal;
    shown(&state, &[first, second]);
    state.inspect.paths = Paths::Hidden;
    shown(&state, &[]);
    let hidden = toolpath_overlay(&state);
    assert!(hidden.lines.is_empty() && hidden.arrows.is_empty() && shown_move_kinds(&state).is_empty());
    assert!(state.has_toolpaths());
    state.show_all_paths = false;
    state.sim = None;
    shown(&state, &[second]);
}

#[test]
fn current_cannot_show_a_stale_timeline_or_reuse_a_replaced_operation_name() {
    let (mut state, e) = document();
    state.sim = Some(crate::state::Sim::new());
    state.inspect.paths = crate::play_inspect::Paths::Current;
    let mut script = crate::egui_app::shell::cached_script(&mut state);
    shown(&state, &[e]);
    state.doc_version += 1;
    shown(&state, &[]);
    state.sim_script_cache = Some((state.doc_version, Arc::clone(&script)));
    shown(&state, &[e]);
    Arc::make_mut(&mut script).ops[0] = "Other".into();
    state.sim_script_cache = Some((state.doc_version, script));
    shown(&state, &[]);
}

#[test]
fn even_an_existing_current_script_cannot_reveal_a_suppressed_operation() {
    let (mut state, e) = document();
    state.sim = Some(crate::state::Sim::new());
    state.inspect.paths = crate::play_inspect::Paths::Current;
    crate::egui_app::shell::cached_script(&mut state);
    shown(&state, &[e]);
    let edit = camcraft_app::commands::EditOperationParams::with_suppressed(&state.world, OP, true).expect("suppress");
    state.history.execute(&state.world, edit);
    shown(&state, &[]);
    assert!(!state.has_toolpaths());
}

#[test]
fn a_paused_key_before_the_first_scene_shares_its_walk_even_if_the_browser_selection_changes() {
    use crate::path_overlay::shown_move_kinds;
    let (mut state, _) = document();
    state.sim = Some(crate::state::Sim::new());
    state.inspect.paths = crate::play_inspect::Paths::Current;
    crate::egui_app::shell::cached_script(&mut state);
    let key = shown_move_kinds(&state);
    assert!(!key.is_empty());
    state.show_all_paths = true;
    state.selection.clear();
    let (again, costs) = crate::frame_cost::record(|| shown_move_kinds(&state));
    assert_eq!(key, again);
    assert!(!costs.iter().any(|c| matches!(c.name, "view/paths.build" | "view/move_kinds.build")));
}

#[test]
fn the_operation_eye_can_hide_the_selected_path() {
    let (mut state, e) = document();
    shown(&state, &[e]);
    state.hidden_paths.push(OP.into());
    shown(&state, &[]);
    state.hidden_paths.clear();
    shown(&state, &[e]);
}

#[test]
fn the_setup_eye_and_active_setup_both_change_which_paths_draw() {
    let (mut state, e) = document();
    let w = &state.world;
    for name in ["Setup1", "Setup2"] {
        state.history.execute(w, CreateSetup::new(w, Some(name), None).expect("setup"));
    }
    state.history.execute(w, ActivateSetup::new(w, Some("Setup2")).expect("other setup"));
    shown(&state, &[]);
    state.shown_setups.push("Setup1".into());
    shown(&state, &[e]);
    state.shown_setups.clear();
    shown(&state, &[]);
    state.history.execute(w, ActivateSetup::new(w, Some("Setup1")).expect("home setup"));
    shown(&state, &[e]);
}

#[test]
fn a_new_history_never_reuses_ids_from_an_earlier_document() {
    let (mut state, e) = document();
    shown(&state, &[e]);
    state.history.clear();
    shown(&state, &[e]);
}

#[test]
fn the_display_revision_keeps_both_paths_in_program_order() {
    let (mut state, first) = document();
    state.show_all_paths = true;
    let w = &state.world;
    let second = camcraft_app::testkit::model(w, "Contour2");
    let op = model::operation_of(w, &first).expect("operation");
    let tp = model::toolpath_of(w, &first).expect("path");
    second.entity_view(w).set(op).set(tp);
    let set_order = |entity: Entity, n| {
        let mut meta = model::operation_meta_of(w, &entity);
        meta.order = Some(n);
        entity.entity_view(w).set(meta);
    };
    set_order(first, 1);
    set_order(second, 2);
    shown(&state, &[first, second]);
    set_order(second, 0);
    shown(&state, &[second, first]);
}

// Simulate and Deviate share a single walk. Hiding a path changes the
// drawing but leaves the program intact.
fn check_gate(state: &State, has_paths: bool, builds: u32) {
    let (_, costs) = crate::frame_cost::record(|| {
        assert_eq!(state.has_toolpaths(), has_paths);
        assert_eq!(state.has_toolpaths(), has_paths);
    });
    let count: u32 = costs.iter().filter(|c| c.name == "view/has_paths.build").map(|c| c.count).sum();
    assert_eq!(count, builds);
}

#[test]
fn the_program_gate_ignores_the_eye_and_selection_but_observes_history() {
    let (mut state, _) = document();
    state.history.clear();
    check_gate(&state, true, 1);
    state.selection.clear();
    state.hidden_paths.push(OP.into());
    check_gate(&state, true, 0);
    state.history.clear();
    check_gate(&state, true, 1);
}

#[test]
fn removing_and_restoring_the_last_path_works_without_a_history_step() {
    use camcraft_app::schema::Toolpath;
    use flecs_ecs::prelude::ComponentId;

    let (state, e) = document();
    let w = &state.world;
    let path = model::toolpath_of(w, &e).expect("path");
    check_gate(&state, true, 1);
    e.entity_view(w).remove(Toolpath::entity_id(w));
    check_gate(&state, false, 1);
    e.entity_view(w).set(path);
    check_gate(&state, true, 1);
}
