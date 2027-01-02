//! #9782: a refusal that comes while an import runs is shown, however old
//! the import is. The seconds readout of a running import wrote over the
//! status line in each frame from its first second on, after the frame's
//! commands and before the paint, so the refusal was never seen. The test
//! sets the time: the harness steps the frame clock, and the import's own
//! age is set by `age_import_for_test`. The test holds the import's sender,
//! so the import cannot end during the frames.
//! Gate map: covers ui::state_import_run, ui::egui_app::view_notices, ui::egui_app::status_alert.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use super::super::super::status_alert;
use super::super::*;
use super::{painted, shows};

/// What the window says, for a failed assertion.
fn said(h: &Harness<'static, ShellUi>) -> String {
    let texts: Vec<String> = painted(h).into_iter().map(|(t, _)| t).collect();
    format!("status {:?}; painted {texts:?}", h.state().state.status)
}

#[test]
fn a_refusal_shows_during_an_import_whatever_the_time_between_frames() {
    let why = "cannot add an operation: no tool";
    for (step, old_import) in [(0.001, false), (5.0, true)] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(1280.0, 720.0))
            .with_step_dt(step)
            .build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        let (_tx, rx) = std::sync::mpsc::channel();
        let _flags = h.state_mut().state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
        if old_import {
            h.state_mut().state.age_import_for_test();
        }
        *h.state_mut().state.status = "saved part.camproj".to_owned();
        h.run_steps(2);
        assert!(!shows(&h, "saved part.camproj"), "{step} s a frame: the progress row speaks while the import runs");
        *h.state_mut().state.status = why.to_owned();
        h.run_steps(2);
        assert!(h.state().state.import_in_progress(), "{step} s a frame: the import still runs");
        assert_eq!(h.state().state.status, why, "{step} s a frame: the refusal stays on the status line");
        assert!(shows(&h, why), "{step} s a frame: the refusal shows: {}", said(&h));
    }
}

#[test]
fn a_refused_command_keeps_its_words_while_an_old_import_runs() {
    let mut h = shell_harness();
    h.run();
    let (_tx, rx) = std::sync::mpsc::channel();
    let _flags = h.state_mut().state.import_with_for_test(std::path::PathBuf::from("bracket.step"), rx);
    h.state_mut().state.age_import_for_test();
    // The order of a real frame: the command is refused, then the import is polled.
    h.state_mut().state.pending.push_back(CommandKind::DeleteByName("nobody".into()));
    h.run_steps(2);
    let state = &h.state().state;
    assert!(state.import_in_progress(), "the import still runs");
    let (_, why) = state.feedback.clone().expect("the command is refused");
    assert_eq!(state.status, why, "the refusal stays on the status line");
    assert!(status_alert::is_alert(state), "it is an alert: {why}");
    assert!(shows(&h, &why), "the refusal shows: {}", said(&h));
}
