//! Test helpers: the Display menu's mode drop-down (#5497) - find it by the
//! mode it shows, and pick a mode from its list as a user does.
//! Provenance: our own test helpers over our own menu; no vendor material.

use egui_kittest::kittest::Queryable;

use super::*;

/// The mode drop-down of the open menu: it shows the current mode as its value.
pub(super) fn mode_combo<'a>(h: &'a Harness<'static, ShellUi>) -> egui_kittest::Node<'a> {
    let now = h.state().state.display.label();
    h.query_all_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some(now))
        .next()
        .expect("the display-mode drop-down shows the current mode")
}

/// Open the drop-down and pick `mode` from its list, as a user does.
pub(super) fn pick_mode(h: &mut Harness<'static, ShellUi>, mode: crate::state::DisplayMode) {
    mode_combo(h).click();
    h.run_steps(3);
    h.query_all_by_label(mode.label()).last().expect("the mode is in the list").click();
    h.run_steps(3);
}
