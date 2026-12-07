//! #225: the Feeds tab shows the op tool's spindle speed in an editable
//! row with an rpm / surface speed switch. Provenance: our own page law.

use super::*;

#[test]
fn the_feeds_tab_offers_the_spindle_speed_and_its_unit_switch() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool and cutting data").click();
    harness.run();
    assert!(harness.query_by_label("Spindle speed").is_some(), "the row stands on the Feeds tab");
    assert!(!harness.state().state.spindle_as_vc);
    // By AccessKit, not by place: the row can sit under the fold (#4484).
    harness.get_by_label("rpm").click_accesskit();
    harness.run();
    assert!(harness.state().state.spindle_as_vc, "the switch shows surface speed");
    assert!(harness.query_by_label("surface").is_some(), "the switch now reads 'surface'");
}

#[test]
fn operation_spindle_speed_is_blank_by_default_edits_and_clears() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Feeds").click();
    harness.run();
    let op_name = harness.state().state.op_ui.name.clone();
    assert!(harness.query_by_label("Operation spindle speed").is_some(), "op override row on Feeds tab");
    let op_before = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op");
    assert_eq!(op_before.spindle_rpm, None, "blank by default");

    // Typing a speed commits one EditOperationSpindleRpm command without changing Tool::rpm.
    let tool_rpm_before = camcraft_app::model::find_by_name(&harness.state().state.world, &op_before.tool)
        .and_then(|e| camcraft_app::model::tool_of(&harness.state().state.world, &e))
        .expect("tool")
        .rpm;
    let field = harness.get_by_label("Operation spindle speed");
    field.focus();
    field.type_text("4800");
    harness.key_press(egui::Key::Enter);
    harness.run();

    let op_after = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op after edit");
    assert_eq!(op_after.spindle_rpm, Some(4800.0));
    let tool_rpm_after = camcraft_app::model::find_by_name(&harness.state().state.world, &op_after.tool)
        .and_then(|e| camcraft_app::model::tool_of(&harness.state().state.world, &e))
        .expect("tool")
        .rpm;
    assert_eq!(tool_rpm_after, tool_rpm_before, "tool speed stays unchanged for other operations");

    // Clear button restores None.
    harness.get_by_label("Clear").click_accesskit();
    harness.run_steps(3);
    let op_cleared = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op after clear");
    assert_eq!(op_cleared.spindle_rpm, None);
}

#[test]
fn operation_spindle_speed_left_untouched_sends_no_command() {
    for override_rpm in [None, Some(4800.0)] {
        for as_vc in [false, true] {
            let mut h = shell_harness();
            h.run();
            let op_name = h.state().state.op_ui.name.clone();
            if let Some(r) = override_rpm {
                let s = &mut h.state_mut().state;
                let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(
                    &s.world,
                    &op_name,
                    Some(r),
                )
                .expect("seed override");
                s.history.execute(&s.world, cmd);
            }
            h.state_mut().state.spindle_as_vc = as_vc;
            h.get_by_label("Feeds").click();
            h.run_steps(3);

            for key in [Some(egui::Key::Enter), Some(egui::Key::Tab), Some(egui::Key::Escape), None] {
                let before_len = h.state().state.history.done_len();
                let n = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Operation spindle speed");
                n.scroll_to_me();
                h.run_steps(2);
                let n = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Operation spindle speed");
                n.focus();
                h.run();
                if let Some(k) = key {
                    h.key_press(k);
                } else {
                    h.get_by_label("Feeds").click();
                }
                h.run_steps(3);
                assert_eq!(h.state().state.history.done_len(), before_len, "no command queued for {override_rpm:?} vc={as_vc} key={key:?}");
                let cur = camcraft_app::model::find_by_name(&h.state().state.world, &op_name)
                    .and_then(|e| camcraft_app::model::operation_of(&h.state().state.world, &e))
                    .expect("op");
                assert_eq!(cur.spindle_rpm.map(f64::to_bits), override_rpm.map(f64::to_bits));
            }
        }
    }
}
