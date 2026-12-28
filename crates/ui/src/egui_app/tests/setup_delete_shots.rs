//! Evidence of the question before a setup with operations is deleted, dark.
//! Opt-in: an ignored test that writes a PNG only when
//! `CAMCRAFT_SETUP_DELETE_SHOTS_OUT` names a folder. Asserts the question.
//! Provenance: our own test; no HSMWorks material involved.

use super::*;

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_SETUP_DELETE_SHOTS_OUT"]
fn render_setup_delete_question() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let Some(out) = std::env::var_os("CAMCRAFT_SETUP_DELETE_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named("dark".to_owned()));
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(4);
    let first = camcraft_app::setup::names(&h.state().state.world).first().cloned().expect("a setup");
    h.state_mut().state.pending.push_back(CommandKind::DeleteSetup(first));
    h.run_steps(6);
    let ask = h.state().state.delete_ask.as_ref().expect("the question");
    assert!(!ask.rows.is_empty(), "the seeded operations go with the setup");
    h.render().expect("render").save(out.join("setup-delete-question-dark.png")).expect("save image");
}
