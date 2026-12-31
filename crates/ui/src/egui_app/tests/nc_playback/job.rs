//! #2221. Exercise the same worker and frame poll as a desktop window.
//! Provenance: CamCraft's post worker landing tests and our slot fixture.
use super::{H, PASS, State, choices, choose, confirm, fixture, open};
use crate::{egui_app::view_pass, nc};
use std::time::{Duration, Instant};

fn ready() -> H {
    let mut h = fixture(true, true);
    open(&mut h);
    choices(&mut h);
    choose(&mut h, "Document · Shop mill");
    confirm(&mut h);
    h.state_mut().state.post_jobs.background = true;
    h
}

fn queued() -> H {
    let mut h = ready();
    let st = &mut h.state_mut().state;
    nc::start(st);
    assert!(st.nc.setup.is_none() && st.nc.play.is_none());
    assert!(st.nc.job.preparing(), "{}", st.status);
    assert!(view_pass::state_redraw_delay(st, Duration::MAX, false).is_some_and(|d| d < Duration::from_secs(1)));
    h
}

fn settle(st: &mut State) {
    let start = Instant::now();
    while st.nc.job.busy() {
        assert!(start.elapsed() < Duration::from_secs(90), "NC preparation did not settle");
        std::thread::sleep(Duration::from_millis(5));
        nc::job::poll(st);
    }
}

#[test]
fn a_finished_check_only_opens_on_its_own_document() {
    let mut h = queued();
    let st = &mut h.state_mut().state;
    let id = st.document_id();
    st.new_document();
    assert_ne!(st.document_id(), id);
    nc::job::poll(st);
    assert!(!st.nc.job.busy() && st.nc.play.is_none() && st.sim.is_none());
    assert!(st.activate_document(id));
    settle(st);
    let p = st.nc.play.as_ref().expect("playback opened");
    assert_eq!(p.view.program, PASS);
    assert!(p.report.notes.iter().all(|s| !s.contains("Prepared in the window")), "{:?}", p.report.notes);
    assert!(st.sim.is_some());
}

#[test]
fn cancel_drops_the_answer_even_if_it_was_already_sent() {
    let mut h = queued();
    let st = &mut h.state_mut().state;
    st.nc.job.cancel();
    assert!(!st.nc.job.preparing());
    settle(st);
    assert!(st.nc.play.is_none() && st.sim.is_none());
}

#[test]
fn a_later_project_simulation_wins_even_without_an_edit() {
    for from_tree in [false, true] {
        let (mut h, original) = super::external_setup_over_document();
        let st = &mut h.state_mut().state;
        st.post_jobs.background = true;
        nc::start(st);
        assert!(st.nc.job.preparing());
        if from_tree {
            crate::egui_app::tree_menu::play_from(st, &original[0]);
        } else {
            super::panes::run_cmd(super::Cmd::Simulate, st);
        }
        assert!(!st.nc.job.preparing());
        assert!(st.sim.is_some());
        settle(st);
        assert!(st.nc.play.is_none() && st.sim.is_some());
        assert_eq!(super::shell::cached_script(st).ops, original);
    }
}

#[test]
fn a_project_edit_invalidates_pending_playback() {
    let mut h = queued();
    let st = &mut h.state_mut().state;
    let at = super::Location { pos: super::Point3::new(1., 2., 3.), rot: super::IDENTITY_Q };
    st.history.execute(&st.world, super::SetWcsOrigin::new(&st.world, at).expect("move the work origin"));
    settle(st);
    assert!(st.nc.play.is_none() && st.sim.is_none());
    assert!(st.status.contains("Setup changed"), "{}", st.status);
}

#[test]
fn a_session_post_keeps_the_world_in_the_window_and_explains_why() {
    let mut h = ready();
    let st = &mut h.state_mut().state;
    camcraft_app::session_files::add_post("nc-session-2221.cps", "// unused").expect("session post");
    nc::start(st);
    assert!(!st.nc.job.busy());
    let p = st.nc.play.as_ref().expect("window fallback");
    assert!(p.report.notes.iter().any(|s| s.contains("nc-session-2221.cps")));
}
