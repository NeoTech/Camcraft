//! #6123: every surface reads one post hold (`operation::post_hold`), the
//! predicate of MCP's status word, verify's `held_by` and the post. The
//! UI counts the same live warnings as MCP, the post dialog never says
//! "Ready" for a refused operation, the Issues card's Fixture check reads
//! the live warnings as the operation's word does, and the hold is
//! computed once per change, not per frame (#2201).
//! Provenance: our own tests; no HSMWorks material involved.

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{H, seeded};
use super::super::*;
use crate::egui_app::issues_card::checks::{Check, Verdict};
use crate::egui_app::post_dialog_tabs::op_status_label;
use crate::operation_state::{OperationState, Word};
use camcraft_app::operation::{OpStatus, post_hold, status_of, status_word};
use camcraft_app::schema::Toolpath;
use camcraft_app::verify::Warning;

fn contour(h: &H) -> flecs_ecs::prelude::Entity {
    model::find_by_name(&h.state().state.world, "Contour1").expect("the seed's op")
}

#[test]
fn the_ui_reads_the_same_post_hold_as_mcp_and_the_post_dialog_never_says_ready() {
    let mut h = seeded();
    {
        let (w, e) = (&h.state().state.world, contour(&h));
        let (os, hold) = (OperationState::of(w, &e), post_hold(w, &e));
        assert!(hold.holds() && hold.blocking > 0, "the seed's shank hits hold the post: {hold:?}");
        assert_eq!((os.word, os.warnings, os.refusing), (Word::PostRefused, hold.warnings, hold.blocking), "{os:?}");
        assert_eq!(status_word(status_of(w, &e), &hold), "unsafe");
        assert_eq!(op_status_label(w, &e, false), "Post refused");
    }
    // A clean path with review notes alone: the post refuses it too.
    generate_shallow(&mut h);
    {
        let (w, e) = (&h.state().state.world, contour(&h));
        assert_eq!(op_status_label(w, &e, false), "Ready", "the clean path is ready");
        let mut meta = model::operation_meta_of(w, &e);
        meta.needs_review = vec!["a test review note".into()];
        e.entity_view(w).set(meta);
    }
    h.run_steps(2);
    let (w, e) = (&h.state().state.world, contour(&h));
    let (os, hold) = (OperationState::of(w, &e), post_hold(w, &e));
    assert_eq!((hold.blocking, hold.review), (0, 1), "{hold:?}");
    assert_eq!(os.word, Word::PostRefused, "{os:?}");
    assert_eq!(os.refusal_line().as_deref(), Some("it needs review before posting"));
    assert_eq!(status_word(status_of(w, &e), &hold), "needs_review");
    assert_eq!(op_status_label(w, &e, false), "Post refused");
    assert_eq!(op_status_label(w, &e, true), "Suppressed");
}

/// The suppressed arm of `PostHold::holds`: an operation out of the program
/// holds nothing, whatever its warnings, so its word is "ok" and it is not
/// held (MCP and verify read the same `holds`).
#[test]
fn a_suppressed_operation_holds_nothing_whatever_its_warnings() {
    let h = seeded();
    let (w, e) = (&h.state().state.world, contour(&h));
    let mut op = model::operation_of(w, &e).expect("the seed's op");
    op.suppressed = true;
    e.entity_view(w).set(op);
    let hold = post_hold(w, &e);
    assert!(hold.suppressed && hold.blocking > 0, "the shank hits stay counted: {hold:?}");
    assert!(!hold.holds(), "a suppressed op holds nothing: {hold:?}");
    assert_eq!(status_word(OpStatus::Ok, &hold), "ok");
}

/// The Fixture check reads the live warnings, as the operation's word
/// does: a stale cached first-traverse fixture finding, which the live
/// recheck drops, never fails the check beside a word that is not refused.
#[test]
fn the_fixture_check_and_the_operation_word_read_the_same_live_warnings() {
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let (w, e) = (&h.state().state.world, contour(&h));
        let tp = model::toolpath_of(w, &e).expect("generated");
        let low = Warning::FirstTraverseLow { at: 0, height_mm: 1.0, top_mm: 50.0, fixture: true, tilted: false };
        e.entity_view(w).set(Toolpath::new(tp.path.clone(), vec![low]));
    }
    h.state_mut().state.doc_version += 1;
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    let refused = OperationState::read(st, &contour_of(st)).word == Word::PostRefused;
    let fixture = st.check_rows().into_iter().find(|r| r.check == Check::Fixture).map(|r| r.verdict);
    assert_eq!(fixture == Some(Verdict::Failed), refused, "the Fixture check and the op word agree: {fixture:?}");
}

fn contour_of(st: &crate::state::State) -> flecs_ecs::prelude::Entity {
    model::find_by_name(&st.world, "Contour1").expect("the seed's op")
}

/// The hold is computed once per change: frames without an edit reuse it.
#[test]
fn the_post_hold_is_computed_once_per_change_not_per_frame() {
    let mut h = seeded();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    let settled = h.state().state.checks_cache.holds.computed();
    assert!(settled > 0, "the Browser and the band read the hold");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.holds.computed(), settled, "ten frames, no edit: no recheck");
    h.state_mut().state.doc_version += 1;
    h.run_steps(5);
    let edited = h.state().state.checks_cache.holds.computed();
    assert!(edited > settled, "an edit computes the hold again");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.holds.computed(), edited, "and then reuses it");
}
