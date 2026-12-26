//! #8124: the Face page states the stepover that a picked exit made of the
//! typed one, beside the typed one, for the path that is current only.
//! Provenance: our own page law; no vendor material consulted.

use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::commands::GenerateOperation;
use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, OpStatus};
use camcraft_app::path_picks::PathPick;
use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;

use super::super::dialog_tests::{face, opened, page};
use super::super::op_tabs::{SEC_GEO, SEC_PASSES};
use super::super::test_harness::Harness;
use crate::operation_state::{OperationState, Word};
use crate::state::{CommandKind, State};

const LINE: &str = "stepover for the exit point: typed 3.000 mm, used 2.800 mm";

/// The default page's Face (60 mm of stock, a 4 mm tool, 20 rows at 3 mm)
/// from the low corner to an exit at `exit_x` on the far edge, generated.
fn generated(exit_x: f64) -> Harness<'static, State> {
    let mut params = face();
    if let OpParams::Face { picks, .. } = &mut params {
        picks.path.start = vec![PathPick::xy(Point2::new(-29.0, -29.0))];
        picks.path.exit = vec![PathPick::xy(Point2::new(exit_x, 29.0))];
    }
    let mut state = opened(params);
    let made = GenerateOperation::new(&state.world, "Op").expect("generates");
    state.history.execute(&state.world, made);
    state.doc_version += 1;
    state.sync_ops_ui();
    state.op_tab = SEC_PASSES;
    let mut h = page(state);
    h.run_steps(3);
    h
}

#[test]
fn the_passes_tab_states_the_typed_and_the_used_stepover() {
    // 20 rows end on the start's side: the exit across takes 21.
    let mut h = generated(29.0);
    assert_eq!(h.query_all_by_label_contains(LINE).count(), 1, "beside the typed stepover");
    assert_eq!(h.query_all_by_label_contains("20 rows end on the other side, 21 rows end on").count(), 1, "with the reason");
    // An edit that is not applied: the number belongs to the old path.
    if let OpParams::Face { stepover, .. } = &mut h.state_mut().op_ui.params {
        *stepover = 2.0;
    }
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains(LINE).count(), 0, "not beside an edited stepover");
}

#[test]
fn an_exit_that_the_typed_stepover_reaches_states_nothing() {
    let h = generated(-29.0);
    assert_eq!(h.query_all_by_label_contains("stepover for the exit point").count(), 0);
}

/// How often the page has the line.
fn lines(h: &Harness<'static, State>) -> usize {
    h.query_all_by_label_contains("stepover for the exit point").count()
}

/// `queue` one command, run it and paint again.
fn after(h: &mut Harness<'static, State>, queue: CommandKind) {
    h.state_mut().pending.push_back(queue);
    h.state_mut().drain_actions();
    h.run_steps(3);
}

fn new_stock() -> CommandKind {
    CommandKind::SetStock { shape: StockShape::Box { dx: 60.0, dy: 50.0, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 }
}

/// An inch page states inches, also for a path of the time before the change;
/// the operation needs no look, and Issues can still read the note.
#[test]
fn an_inch_page_states_the_stepovers_in_inches() {
    let mut h = generated(29.0);
    assert_eq!(reads(&h), (Word::UpToDate, OpStatus::Ok), "the exit is reached: nothing to look at");
    let e = model::find_by_name(&h.state().world, "Op").expect("op");
    assert!(crate::path_notes::of(&h.state().world, &e).1.iter().any(|n| n.contains(LINE)), "a quiet note");
    let st = h.state_mut();
    st.history.execute(&st.world, camcraft_app::commands::SetUnits::new(&st.world, Unit::Inches).expect("units"));
    st.doc_version += 1;
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains("typed 0.11811 in, used 0.11024 in").count(), 1);
    assert_eq!(h.query_all_by_label_contains("typed 3.000 mm").count(), 0, "one unit on the page");
}

/// The word of the operation, and what its path says.
fn reads(h: &Harness<'static, State>) -> (Word, OpStatus) {
    let st = h.state();
    let e = model::find_by_name(&st.world, "Op").expect("op");
    (OperationState::read(st, &e).word, operation::status_of(&st.world, &e))
}

#[test]
fn a_path_that_is_not_current_states_nothing() {
    let mut h = generated(29.0);
    after(&mut h, new_stock());
    assert_eq!(reads(&h), (Word::Stale, OpStatus::Stale));
    assert_eq!(lines(&h), 0, "the stock changed: the path is stale");
}

#[test]
fn a_boundary_edit_or_a_tool_edit_that_is_not_applied_states_nothing() {
    for edit in ["extension", "tool"] {
        let mut h = generated(29.0);
        assert_eq!(lines(&h), 1);
        let ui = &mut h.state_mut().op_ui;
        match edit {
            "tool" => ui.tool = "another tool".into(),
            _ => ui.area.extension = 3.0,
        }
        h.run_steps(3);
        assert!(h.state().has_page_edits(), "{edit}");
        assert_eq!(lines(&h), 0, "{edit}: the number belongs to the path before the edit");
    }
}

#[test]
fn a_suppressed_operation_states_the_number_of_a_current_path_only() {
    let mut h = generated(29.0);
    after(&mut h, CommandKind::SuppressOperation { name: "Op".into(), suppressed: true });
    assert_eq!((reads(&h), lines(&h)), ((Word::Suppressed, OpStatus::Ok), 1), "the path is current");
    after(&mut h, new_stock());
    assert_eq!((reads(&h), lines(&h)), ((Word::Suppressed, OpStatus::Stale), 0), "the word hides that the path is stale");
}

#[test]
fn a_blocked_operation_with_a_stale_path_states_nothing() {
    let mut h = generated(29.0);
    after(&mut h, CommandKind::DeleteByName("EM-0400-2FL".into()));
    assert_eq!(reads(&h), (Word::Blocked, OpStatus::Stale));
    assert_eq!(lines(&h), 0, "the tool is gone: the word hides that the path is stale");
}

#[test]
fn a_path_from_before_a_failed_generation_states_nothing() {
    let mut h = generated(29.0);
    let st = h.state_mut();
    let why = camcraft_app::commands::CommandError::Machining("refused".into());
    let record = camcraft_app::commands::RecordGenerationFailure::new(&st.world, "Op", &why).expect("a record");
    st.history.execute(&st.world, record);
    st.doc_version += 1;
    h.run_steps(3);
    assert_eq!(reads(&h), (Word::Failed, OpStatus::Failed));
    let e = model::find_by_name(&h.state().world, "Op").expect("op");
    assert!(model::toolpath_nonempty(&h.state().world, &e), "the old path stays");
    assert_eq!(lines(&h), 0, "it is not the path of these inputs");
}

#[test]
fn the_exit_hint_says_what_an_exit_on_the_other_side_does() {
    let mut state = opened(face());
    state.op_tab = SEC_GEO;
    let mut h = page(state);
    h.run_steps(2);
    h.get_by_label("Choose the exit point").click();
    h.run_steps(3);
    let says = |t: Option<String>| t.is_some_and(|t| t.contains("takes one more row at a smaller stepover"));
    let said = h.query_all_by(|_| true).any(|n| says(n.accesskit_node().description()) || says(n.accesskit_node().label()));
    assert!(said, "the group says it");
}
