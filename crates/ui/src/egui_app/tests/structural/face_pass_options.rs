//! #9902: Face one-way passes, direction angle, and stepover overrun UI controls.
//! Provenance: our own operation page and the public AccessKit API.

use super::*;
use camcraft_app::operation::OpType;
use egui::accesskit::Role;

fn face_opts(params: &OpParams) -> (bool, f64, f64) {
    let OpParams::Face { picks, .. } = params else {
        panic!("expected Face parameters");
    };
    (picks.one_way, picks.direction_angle, picks.stepover_overrun)
}

fn live(h: &Harness<'static, ShellUi>) -> (bool, f64, f64) {
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, "Face1").unwrap();
    face_opts(&model::operation_of(&st.world, &entity).unwrap().params)
}

#[test]
fn face_pass_options_controls_apply_and_undo() {
    let _g = snapshot_guard();
    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &["EM-0600-4FL"]);
    crate::actions::add_operation(&mut h.state_mut().state, OpType::Face.ordinal());
    h.run_steps(2);
    h.get_by_label("Passes").click();
    h.run_steps(2);

    assert_eq!(live(&h), (false, 0.0, 0.0));

    let one_way_cb = h.get_by_role_and_label(Role::CheckBox, "One-way passes");
    one_way_cb.scroll_to_me();
    h.run();
    h.get_by_role_and_label(Role::CheckBox, "One-way passes").click();
    h.run_steps(2);

    let angle_spin = h.get_by_role_and_label(Role::SpinButton, "Direction angle");
    angle_spin.scroll_to_me();
    h.run();
    h.get_by_role_and_label(Role::SpinButton, "Direction angle").click();
    h.run();
    h.input_mut().events.push(Event::Text("45".to_owned()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);

    // Defocus Direction angle (Enter advances the field ring) before clicking Stepover overrun.
    h.get_by_role_and_label(Role::Label, "Stepover overrun").scroll_to_me();
    h.run();
    h.get_by_role_and_label(Role::Label, "Stepover overrun").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, "Stepover overrun").click();
    h.run();
    for key in ["1", ".", "5"] {
        h.get_by_role_and_label(Role::SpinButton, "Stepover overrun").type_text(key);
        h.run_steps(2);
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(2);

    assert_eq!(face_opts(&h.state().state.op_ui.params), (true, 45.0, 1.5));
    assert_eq!(live(&h), (false, 0.0, 0.0), "editing only changes the draft");

    h.get_by_label("Apply").scroll_to_me();
    h.run();
    h.get_by_label("Apply").click();
    h.run_steps(2);
    assert_eq!(live(&h), (true, 45.0, 1.5));

    {
        let st = &mut h.state_mut().state;
        assert!(st.history.undo(&st.world));
    }
    assert_eq!(live(&h), (false, 0.0, 0.0), "one undo restores all three Face pass options");
}
