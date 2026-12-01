//! #2514: the review follow-ups of the ring drag (#2185). A drag of a whole
//! turn, or a typed whole turn, is no history step; a drag of 370 degrees
//! turns 10. A part that moves while the button is held drops the drag, so
//! the release cannot turn about a centre the preview did not use. The
//! press angle comes from the ring point itself, also when points behind
//! the camera are missing from the ring. The Rotate button has its node.
//! Provenance: our own viewport tests over our own drag law; no vendor
//! material consulted.
//! Gate map: covers ui::turn_drag, ui::egui_app::viewport_bar_controls.

use std::f64::consts::{FRAC_PI_4, TAU};

use super::*;

/// Press the Z ring at 45 degrees and drag round it through `turn_deg`,
/// in steps of at most 45 degrees (each motion unwraps by less than half
/// a turn). The button stays down.
fn drag_round(h: &mut Harness<'static, ShellUi>, turn_deg: f64) -> egui::Pos2 {
    let from = z_ring(h, FRAC_PI_4);
    set_pos(h, from);
    button_at(h, egui::PointerButton::Primary, from, true);
    assert!(h.state().state.body_turn.is_some(), "the ring takes the press");
    let steps = (turn_deg.abs() / 45.0).ceil().max(1.0);
    let mut at = from;
    for i in 1..=steps as usize {
        at = z_ring(h, FRAC_PI_4 + (turn_deg * i as f64 / steps).to_radians());
        set_pos(h, at);
    }
    at
}

#[test]
fn a_drag_of_one_whole_turn_adds_no_history_step() {
    let mut h = turning_block();
    let before = block(h.state());
    let to = drag_round(&mut h, 360.0);
    let turned = h.state().state.body_turn.as_ref().map(|d| d.angle.to_degrees()).expect("still turning");
    assert!((turned - 360.0).abs() < 0.5, "the readout counts the whole turn: {turned}");
    button_at(&mut h, egui::PointerButton::Primary, to, false);
    h.run_steps(2);
    let st = &h.state().state;
    assert!(st.body_turn.is_none());
    assert!(!st.history.is_dirty(), "a whole turn changes nothing, so it is no step");
    assert_eq!(block(h.state()).rot.map(f64::to_bits), before.rot.map(f64::to_bits), "no rotation noise");
}

#[test]
fn a_drag_past_one_whole_turn_turns_by_the_remainder() {
    let mut h = turning_block();
    let before = block(h.state());
    let to = drag_round(&mut h, 370.0);
    button_at(&mut h, egui::PointerButton::Primary, to, false);
    h.run_steps(2);
    let st = &h.state().state;
    assert!(st.history.is_dirty(), "the release is one history step");
    assert!(st.status.starts_with("turned Block +10."), "the command carries the 10 degrees: {}", st.status);
    let want = camcraft_app::geometry::quat_mul(camcraft_app::geometry::quat_from_axis_angle(2, 10f64.to_radians()), before.rot);
    let actual = block(h.state()).rot;
    assert!(actual.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.005), "turned 10 degrees about Z: {actual:?}");
}

#[test]
fn a_typed_whole_turn_is_a_note_and_no_history_step() {
    let mut h = turning_block();
    let before = block(h.state());
    h.get_by_label("Axis Z").click();
    h.run();
    h.get_by_label("Rotate angle").click();
    h.run();
    h.get_by_label("Rotate angle").type_text("360");
    h.run();
    h.get_by_label("Set").click();
    h.run_steps(2);
    let st = &h.state().state;
    assert!(!st.history.is_dirty(), "360 degrees is no step");
    assert!(st.status.contains("whole number of turns"), "{}", st.status);
    assert_eq!(block(h.state()), before);
}

#[test]
fn net_turn_reduces_whole_turns_and_keeps_the_sign() {
    for (deg, want) in [(0.0, 0.0), (360.0, 0.0), (-720.0, 0.0), (370.0, 10.0), (-370.0, -10.0), (190.0, -170.0), (180.0, 180.0)] {
        let got = turn_drag::net_turn(f64::to_radians(deg)).to_degrees();
        assert!((got - want).abs() < 1e-9, "{deg} degrees comes to {want}, got {got}");
    }
    assert_eq!(turn_drag::net_turn(TAU), 0.0, "exactly zero, not rounding noise");
    assert!(turn_drag::net_turn(f64::NAN).is_nan());
}

#[test]
fn a_part_that_moves_mid_drag_cancels_the_turn() {
    let mut h = turning_block();
    let before = block(h.state());
    let to = drag_round(&mut h, 20.0);
    // A script (or Ctrl+Z) moves the part while the button is down.
    h.state_mut().state.pending.push_back(CommandKind::MoveModelBy { name: "Block".into(), delta: [5.0, 0.0, 0.0] });
    h.run_steps(2);
    let moved = block(h.state());
    assert_ne!(moved, before, "the move ran");
    let further = z_ring(&h, FRAC_PI_4 + 30f64.to_radians());
    set_pos(&mut h, further);
    let st = &h.state().state;
    assert!(st.body_turn.is_none(), "the drag is dropped");
    assert_eq!(st.status, "turn cancelled: Block moved during the drag");
    button_at(&mut h, egui::PointerButton::Primary, to, false);
    h.run_steps(2);
    assert_eq!(block(h.state()), moved, "the release turns nothing");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    assert!(!h.state().state.history.is_dirty(), "only the move was a step");
    assert_eq!(block(h.state()), before);
}

#[test]
fn the_press_angle_comes_from_the_ring_point_when_points_are_missing() {
    // A Z ring whose points from 0.3 to 0.9 rad fell behind the camera:
    // the fourth segment joins the points at 1.0 and 1.1 rad.
    let phis = [0.0, 0.1, 0.2, 1.0, 1.1];
    let pts: Vec<([f32; 2], f64)> = phis.iter().enumerate().map(|(i, &phi)| ([10.0 * i as f32, 0.0], phi)).collect();
    let rings: turn_drag::RingsPhi = vec![(2usize, pts)];
    let (axis, phi) = turn_drag::ring_hit_phi(&rings, [35.0, 1.0]).expect("on the ring");
    assert_eq!(axis, 2);
    assert!((phi - 1.05).abs() < 1e-12, "the middle of the 1.0..1.1 segment, not list index 3: {phi}");
    assert!(turn_drag::ring_hit_phi(&rings, [35.0, 20.0]).is_none(), "too far from the ring");
}

#[test]
fn the_rotate_button_has_a_named_node_in_the_bar_and_toggles_the_rings() {
    let mut h = shell_harness();
    h.run();
    let pane = super::super::layout::leaf_rect(&h.state().dock, &Tab::Viewport).expect("viewport leaf");
    let rect = h.get_by_role_and_label(egui::accesskit::Role::Button, "Rotate mode").rect();
    let nav = hud(h.state()).nav_rect(viewcube::Nav::Rotate);
    assert!(pane.contains(rect.min) && pane.contains(rect.max), "the button sits inside the viewport");
    assert!((rect.center() - nav.center()).length() < 1.0, "the node covers the painted button");
    assert!(!h.state().state.rotate_handles);
    click_viewport(&mut h, rect.center());
    assert!(h.state().state.rotate_handles, "the button turns Rotate mode on");
    assert_eq!(h.state().state.status, "Rotate: drag a ring on the selected part");
}
