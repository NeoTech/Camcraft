//! Playback view controls exercised through their accessible menu entries.
//! Provenance: our egui display tests and CamCraft's native machine fixture.
//! Gate map: covers ui::egui_app::display_menu, ui::play_inspect.

use super::*;
use crate::play_inspect::Tool;
use crate::state::Sim;
use menu::playback as choices;

fn live_menu() -> Harness<'static, ShellUi> {
    use camcraft_app::machine::Machine;
    let mut h = open_menu();
    let machine = Machine { model: "Mill-turn".into(), kind: Some("mill-turn".into()), ..Machine::default() };
    camcraft_app::testkit::machine(&h.state().state.world, "test-mixed.mch", Some(&machine));
    h.state_mut().state.sim = Some(Sim { t: 0., playing: false, speed: 1. });
    h.run_steps(3);
    h
}

fn pick(h: &mut Harness<'static, ShellUi>, label: &str) {
    let group = match label {
        choices::CURRENT_PATH
        | choices::MOVE_PATH
        | choices::NORMAL_PATH
        | choices::HIDE_PATH
        | choices::REPEAT
        | choices::REVERSE
        | choices::MAP => choices::OPTIONS,
        _ => choices::MENU,
    };
    if !h.query_all_by_label(label).any(|n| n.accesskit_node().toggled().is_some()) {
        h.get_by_label(group).scroll_to_me();
        h.run_steps(10);
        h.get_by_label(group).click();
        h.run_steps(3);
    }
    h.query_all_by_label(label).find(|n| n.accesskit_node().toggled().is_some()).expect("playback display row").scroll_to_me();
    h.run_steps(10);
    let row =
        h.query_all_by_label(label).find(|n| n.accesskit_node().toggled().is_some()).expect("scrolled playback display row");
    row.click();
    h.run_steps(3);
}

#[test]
fn the_holder_can_be_seen_through_without_hiding_the_tool_or_its_motion() {
    let mut h = live_menu();
    let sim = h.state().state.sim;
    let version = h.state().state.doc_version;
    let undo = h.state().state.history.can_undo();
    pick(&mut h, choices::MOVE_PATH);
    pick(&mut h, choices::CLEAR_HOLDER);
    let state = &h.state().state;
    assert_eq!(state.inspect.tool, Tool::ClearHolder);
    assert_eq!(state.inspect.paths, crate::play_inspect::Paths::Move);
    assert!(!state.inspect.hide_point);
    pick(&mut h, choices::COMPLETE);
    let state = &h.state().state;
    assert_eq!(state.inspect.tool, Tool::Complete);
    assert_eq!(state.sim, sim);
    assert_eq!(state.doc_version, version);
    assert_eq!(state.history.can_undo(), undo);
    assert!(state.pending.is_empty());
}

#[test]
fn playback_display_is_simulation_only_and_never_edits_the_document() {
    let idle = open_menu();
    assert!(idle.query_by_label(choices::MENU).is_none());
    let mut h = live_menu();
    let undo = h.state().state.history.can_undo();
    let version = h.state().state.doc_version;
    let sim = h.state().state.sim;
    pick(&mut h, choices::CUTTING);
    assert_eq!(h.state().state.inspect.tool, Tool::Cutting);
    pick(&mut h, choices::HIDDEN);
    assert_eq!(h.state().state.inspect.tool, Tool::Hidden);
    pick(&mut h, choices::POINT);
    pick(&mut h, choices::FIXTURES);
    pick(&mut h, choices::MODEL);
    pick(&mut h, choices::CURRENT_PATH);
    assert_eq!(h.state().state.inspect.paths, crate::play_inspect::Paths::Current);
    pick(&mut h, choices::HIDE_PATH);
    assert_eq!(h.state().state.inspect.paths, crate::play_inspect::Paths::Hidden);
    pick(&mut h, choices::REVERSE);
    pick(&mut h, choices::REPEAT);
    let view = &h.state().state.inspect;
    assert!(view.hide_fixtures && view.hide_point && view.hide_model && view.reverse && view.repeat);
    pick(&mut h, choices::COMPLETE);
    let state = &h.state().state;
    assert_eq!(state.inspect.tool, Tool::Complete);
    assert_eq!(state.sim, sim);
    assert_eq!(state.history.can_undo(), undo);
    assert_eq!(state.doc_version, version);
    assert!(state.pending.is_empty());
    crate::nc::stop(&mut h.state_mut().state);
    h.run_steps(2);
    let after = &h.state().state.inspect;
    assert_eq!(after.paths, crate::play_inspect::Paths::Normal);
    assert!(!after.hide_fixtures && !after.hide_model && !after.hide_point && !after.reverse && !after.repeat);
}

#[test]
fn a_turning_move_can_stay_isolated_while_the_map_shows_its_operation() {
    use crate::play_inspect::Paths;
    let mut h = live_menu();
    let before = &h.state().state;
    let snapshot = (before.history.revision(), before.doc_version, before.sim);
    pick(&mut h, choices::MOVE_PATH);
    assert_eq!(h.state().state.inspect.paths, Paths::Move);
    pick(&mut h, choices::MAP);
    let after = &h.state().state;
    assert!(after.inspect.map.open);
    assert_eq!(after.inspect.paths, Paths::Move);
    assert_eq!((after.history.revision(), after.doc_version, after.sim), snapshot);
    assert!(after.pending.is_empty());
}

#[test]
fn map_layers_control_only_the_map_on_a_generated_transfer() {
    use camcraft_app::{
        cl::{Move, MoveKind, Toolpath},
        geometry::Point3,
        sim::{Traverse, script},
    };
    use egui::accesskit::{Role, Toggled};
    let mut h = live_menu();
    let p = Point3::new;
    let mut a = Toolpath::default();
    let mut b = Toolpath::default();
    a.moves.push(Move::new(MoveKind::Feed, p(0., 5., 3.), p(0., 5., 0.), Some(60.)));
    b.moves.push(Move::new(MoveKind::Feed, p(4., 0., 3.), p(-4., 0., 3.), Some(90.)));
    let sc = script([("Face", &a), ("Pocket", &b)], &Traverse::default());
    let at = sc.cum[sc.connectors[0]];
    let st = &mut h.state_mut().state;
    st.sim_script_cache = Some((st.doc_version, std::sync::Arc::new(sc)));
    st.sim.as_mut().unwrap().t = at;
    let snapshot = (st.sim, st.history.revision(), st.doc_version, st.inspect.paths);
    pick(&mut h, choices::MAP);
    for label in ["Feeds", "Rapids", "Connections", "Points"] {
        for wanted in [Toggled::False, Toggled::True] {
            h.get_by_role_and_label(Role::CheckBox, label).click();
            h.run_steps(3);
            let node = h.get_by_role_and_label(Role::CheckBox, label);
            assert_eq!(node.accesskit_node().toggled(), Some(wanted), "{label}");
            let st = &h.state().state;
            assert_eq!((st.sim, st.history.revision(), st.doc_version, st.inspect.paths), snapshot);
        }
    }
}

#[test]
fn a_move_map_opens_outside_the_display_menu_and_closes_without_an_edit() {
    let mut h = live_menu();
    let version = h.state().state.doc_version;
    let sim = h.state().state.sim;
    pick(&mut h, choices::MAP);
    assert!(h.state().state.inspect.map.open);
    assert!(!h.state().state.display_menu_open);
    assert!(!h.state().state.inspect.section);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Close map").click();
    h.run_steps(3);
    assert!(!h.state().state.inspect.map.open);
    assert_eq!(h.state().state.doc_version, version);
    assert_eq!(h.state().state.sim, sim);
    assert!(h.state().state.pending.is_empty());
}

#[test]
fn spindle_section_can_change_plane_and_close_before_a_worker_publishes() {
    use crate::turn_section::Meridian;
    let mut h = live_menu();
    pick(&mut h, choices::SECTION);
    assert!(!h.state().state.display_menu_open);
    assert!(h.state().state.inspect.section);
    assert_eq!(h.state().state.inspect.plane, Some(Meridian::Y));
    h.get_by_label("XZ").click();
    h.run_steps(3);
    assert_eq!(h.state().state.inspect.plane, Some(Meridian::X));
    h.get_by_label("Close section").click();
    h.run_steps(3);
    assert!(!h.state().state.inspect.section);
    assert!(h.state().state.pending.is_empty());
}
