//! #5504, the safety-floor review of #5700: the Checks rows close whole
//! classes. Every warning kind that stops the post fails its row or leaves
//! its operation unjudged, so no blocking warning lets a check pass; a
//! setup without a machine keeps the program's travel from passing; the
//! rows come from a cache that `State` owns, keyed by the inputs (a still
//! frame computes nothing, a changed input computes once). The Jobs log
//! frees the ends of a deleted operation and of a replaced document.
//! Gate map: covers ui::egui_app::issues_card (check_class, checks,
//! checks_cache) and ui::gen_worker (ended).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::mpsc;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, LoadMachine, SetSetupMachine, SetStock};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{make_stale, seeded};
use super::*;
use crate::egui_app::issues_card::check_class::{CheckClass, class, every_kind};
use crate::egui_app::issues_card::checks::{self, Verdict};
use crate::unsaved::UnsavedChoice;

/// Put `warnings` on Contour1's current path, as a generation would.
fn set_warnings(h: &mut H, warnings: Vec<camcraft_app::verify::Warning>) {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("op");
    let tp = model::toolpath_of(w, &e).expect("generated");
    e.entity_view(w).set(Toolpath::new(tp.path.clone(), warnings));
}

#[test]
fn no_warning_that_stops_the_post_lets_its_check_pass() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let rows = checks::collect(&h.state().state);
    assert_eq!(rows[0].verdict, Verdict::Passed, "the clean path passes collision first: {rows:?}");
    for warn in every_kind().into_iter().filter(|w| w.blocks_post()) {
        set_warnings(&mut h, vec![warn]);
        let rows = checks::collect(&h.state().state);
        let (collision, fixture) = (&rows[0], &rows[2]);
        match class(&warn) {
            CheckClass::Collision => assert_eq!(collision.verdict, Verdict::Failed, "{warn:?}: {rows:?}"),
            CheckClass::Fixture => assert_eq!(fixture.verdict, Verdict::Failed, "{warn:?}: {rows:?}"),
            CheckClass::Unjudged => {
                assert_eq!(collision.verdict, Verdict::DidNotRun, "{warn:?}: {rows:?}");
                assert_ne!(fixture.verdict, Verdict::Passed, "{warn:?}: {rows:?}");
            }
            CheckClass::Advisory => panic!("{warn:?} stops the post, so it is no advice"),
        }
    }
}

/// The review's case: a first traverse low into the stock (not a fixture)
/// on an otherwise clean current path.
#[test]
fn a_low_first_traverse_into_the_stock_fails_collision() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let low = camcraft_app::verify::Warning::FirstTraverseLow { at: 0, height_mm: 8.0, top_mm: 10.0, fixture: false, tilted: false };
    set_warnings(&mut h, vec![low]);
    let collision = checks::collect(&h.state().state).remove(0);
    assert_eq!(collision.verdict, Verdict::Failed, "{collision:?}");
}

const TOOL: &str = "EM-0400-2FL";

/// Two setups, each with one generated face, a document mill with stated
/// X/Y/Z travel, and Setup2 deliberately without a machine when `split`.
fn two_setups(split: bool) -> State {
    let mut state = State::new();
    let (w, hist) = (&state.world, &mut state.history);
    let stock = || SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock");
    hist.execute(w, stock());
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    hist.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    hist.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
    for i in 1..=2 {
        hist.execute(w, CreateSetup::new(w, None, None).expect("setup"));
        if i > 1 {
            hist.execute(w, stock());
        }
        let name = format!("Face{i}");
        let face = OpParams::Face {
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 3.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(19.5),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        hist.execute(w, CreateOperation::new(w, &name, TOOL, SrcRef::Stock, face).expect("create"));
        hist.execute(w, GenerateOperation::new(w, &name).expect("generate"));
    }
    if split {
        hist.execute(w, SetSetupMachine::new(w, "Setup2", Some((String::new(), None))).expect("no machine"));
    }
    state
}

#[test]
fn a_setup_without_a_machine_keeps_travel_from_passing() {
    let both = checks::collect(&two_setups(false));
    assert_ne!(both[1].verdict, Verdict::Failed, "control: the mill judges both setups: {both:?}");
    let split = checks::collect(&two_setups(true));
    let travel = &split[1];
    assert_eq!(travel.verdict, Verdict::DidNotRun, "{split:?}");
    assert!(travel.cause.starts_with("1 of 2 setups have no machine"), "{travel:?}");
    assert_ne!(split[2].verdict, Verdict::Passed, "nor does fixture pass: {split:?}");
}

/// A Jobs entry for Contour1 that no state records: its worker stopped.
fn lose_contour(h: &mut H) {
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    drop(tx);
    h.run_steps(2);
    assert_eq!(h.state().state.gen_jobs.lost().len(), 1, "the stopped worker is kept");
}

#[test]
fn a_deleted_operation_frees_its_job_ends() {
    let mut h = seeded();
    lose_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, "Contour1").is_none(), "deleted");
    assert!(h.state().state.gen_jobs.lost().is_empty(), "nothing kept: {:?}", h.state().state.gen_jobs.lost());
}

#[test]
fn a_replaced_document_frees_every_job_end() {
    let mut h = seeded();
    lose_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(2);
    crate::actions::resolve_unsaved(&mut h.state_mut().state, UnsavedChoice::DontSave);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.gen_jobs.lost().is_empty() && st.gen_jobs.ended().is_empty(), "nothing of the old document is kept");
}

/// The frame-cost rule (#2238): a still frame computes no Checks rows; a
/// changed input computes them once.
#[test]
fn the_checks_rows_compute_once_for_each_input_change() {
    let mut h = seeded();
    open_card(&mut h);
    h.get_by_label("Checks \u{b7} 1 failed").click();
    h.run_steps(3);
    let still = h.state().state.checks_cache.computed();
    assert!(still >= 1, "computed for the first frame");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.computed(), still, "a still frame computes nothing");
    make_stale(&mut h);
    h.run_steps(3);
    assert_eq!(h.state().state.checks_cache.computed(), still + 1, "a changed input computes once");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.computed(), still + 1);
}
