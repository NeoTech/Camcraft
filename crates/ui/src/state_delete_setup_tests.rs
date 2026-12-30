//! A setup with rows of the program asks first and names them; the answer
//! deletes the rows and the setup in one undo step, and a refusal of any
//! delete leaves everything as it was. The commands, the MCP tool and a
//! script keep their refusal.
//! Provenance: CamCraft's own tests over its own UI state.
//!
//! Gate map: covers ui::state_delete_ask, app::commands::setup_delete.

use std::path::PathBuf;

use camcraft_app::commands::{AddProgramEntry, CreatePatternFolder, ImportModel, SetSetupRelative};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{self, OpType, SrcRef};
use camcraft_app::operation::AfterOperation;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, setup, setup_stock::StockSource};

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn temp(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("camcraft-setup-delete-{}-{tag}", std::process::id()))
}

fn has(state: &State, name: &str) -> bool {
    model::find_by_name(&state.world, name).is_some()
}

/// Two setups. "Setup1" holds Face1, Face2 and Face3; "Setup2" holds Face4.
fn document() -> (State, Vec<String>) {
    let mut state = State::new();
    let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 20.0, 10.0));
    state.history.execute(&state.world, ImportModel::from_mesh("part", mesh));
    state.doc_version += 1;
    run(&mut state, CommandKind::SetStock { shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog tool").1;
    run(&mut state, CommandKind::AddTool { name: TOOL.into(), tool });
    for op in ["Face1", "Face2", "Face3", "Face4"] {
        let params = operation::seed_params(OpType::Face.ordinal());
        run(&mut state, CommandKind::CreateOperation { name: op.into(), tool: TOOL.into(), src: SrcRef::Stock, params });
        assert!(has(&state, op), "{}", *state.status);
    }
    for _ in 0..2 {
        run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    }
    let names = setup::names(&state.world);
    assert_eq!(names.len(), 2, "{names:?}");
    run(&mut state, CommandKind::SetOperationSetup { name: "Face4".into(), setup: Some(names[1].clone()) });
    let face4 = model::find_by_name(&state.world, "Face4").expect("Face4");
    assert_eq!(camcraft_app::program_entry::declared_setup(&state.world, &face4), Some(names[1].clone()), "{}", *state.status);
    (state, names)
}

fn save(state: &mut State, tag: &str) -> Vec<u8> {
    let path = temp(tag);
    run(state, CommandKind::SaveProjectFile(path.clone()));
    let bytes = std::fs::read(&path).expect("the saved project");
    let _ = std::fs::remove_file(&path);
    bytes
}

fn ask(state: &mut State, name: &str) {
    run(state, CommandKind::DeleteSetup(name.into()));
}

fn answer(state: &mut State, delete: bool) {
    let revision = state.delete_ask.as_ref().expect("the question").revision;
    run(state, CommandKind::AnswerDelete { revision, delete });
}

#[test]
fn a_setup_with_operations_asks_and_names_them() {
    let (mut state, names) = document();
    let steps = state.history.done_len();
    ask(&mut state, &names[0]);
    let q = state.delete_ask.as_ref().expect("the question");
    let rows: Vec<&str> = q.rows.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(rows, ["Face1", "Face2", "Face3"]);
    assert_eq!(q.rows_phrase(), "3 operations");
    assert_eq!(q.goes_line(), "Its 3 operations go too: Face1, Face2, Face3.");
    let one = crate::state_delete_ask::DeleteAsk { name: String::new(), revision: 0, takers: Vec::new(), rows: vec![("Contour1".into(), crate::state_delete_ask::RowKind::Operation)] };
    assert_eq!(one.goes_line(), "Its operation goes too: Contour1.");
    let many = crate::state_delete_ask::DeleteAsk { rows: (1..=8).map(|n| (format!("Face{n}"), crate::state_delete_ask::RowKind::Operation)).collect(), ..one };
    assert_eq!(many.goes_line(), "Its 8 operations go too: Face1, Face2, Face3, Face4, Face5, Face6 and 2 more.");
    assert_eq!(state.history.done_len(), steps, "nothing moves before the answer");
    assert!(has(&state, "Face1") && setup::names(&state.world) == names);
}

#[test]
fn cancel_changes_nothing() {
    let (mut state, names) = document();
    let before = save(&mut state, "cancel-a");
    let steps = state.history.done_len();
    ask(&mut state, &names[0]);
    answer(&mut state, false);
    assert!(state.delete_ask.is_none());
    assert_eq!(state.history.done_len(), steps);
    assert_eq!(save(&mut state, "cancel-b"), before);
}

#[test]
fn delete_removes_the_rows_and_the_setup_in_one_step_and_undo_restores_the_file() {
    let (mut state, names) = document();
    let before = save(&mut state, "undo-a");
    let steps = state.history.done_len();
    ask(&mut state, &names[0]);
    answer(&mut state, true);
    assert_eq!(setup::names(&state.world), [names[1].clone()], "{}", *state.status);
    assert!(!has(&state, "Face1") && !has(&state, "Face2") && !has(&state, "Face3") && has(&state, "Face4"));
    assert_eq!(state.history.done_len(), steps + 1, "one undo step");
    run(&mut state, CommandKind::Undo);
    assert_eq!(setup::names(&state.world), names);
    assert!(has(&state, "Face1") && has(&state, "Face2") && has(&state, "Face3"));
    assert_eq!(save(&mut state, "undo-b"), before, "the saved file is the same, byte for byte");
    run(&mut state, CommandKind::Redo);
    assert_eq!(setup::names(&state.world), [names[1].clone()]);
    assert!(!has(&state, "Face2"));
    run(&mut state, CommandKind::Undo);
    assert_eq!(save(&mut state, "undo-c"), before);
}

/// The window is the only door that asks: the command and so the MCP tool and
/// a script keep the refusal of `main`.
#[test]
fn the_command_keeps_its_refusal() {
    let (state, names) = document();
    let err = camcraft_app::commands::DeleteSetup::new(&state.world, &names[0]).err().expect("refused").to_string();
    assert!(err.contains("machines in") && err.contains("move or delete it first"), "{err}");
}

/// A refusal of the setup delete, after the rows were deleted, rolls them back.
#[test]
fn a_refusal_deletes_nothing_and_says_why() {
    let (mut state, names) = document();
    // Setup2 is placed relative to Setup1: the delete of Setup1 refuses by name.
    let link = SetSetupRelative::link(&state.world, &names[1], &names[0], [0.0; 3]).expect("link");
    state.history.execute(&state.world, link);
    state.doc_version += 1;
    assert!(!camcraft_app::setup_relative::dependents(&state.world, &names[0]).is_empty());
    let before = save(&mut state, "refuse-a");
    let (steps, redo) = (state.history.done_len(), state.history.can_redo());
    ask(&mut state, &names[0]);
    answer(&mut state, true);
    assert!(state.status.contains("placed relative to") && state.status.contains("Nothing was deleted"), "{}", *state.status);
    assert!(has(&state, "Face1") && has(&state, "Face3") && setup::names(&state.world) == names);
    assert_eq!((state.history.done_len(), state.history.can_redo()), (steps, redo), "no step is left");
    assert_eq!(save(&mut state, "refuse-b"), before);
}

/// A later setup that takes its stock from here is named in the same question.
#[test]
fn a_setup_whose_stock_a_later_one_takes_is_named_with_the_rows() {
    let (mut state, names) = document();
    run(&mut state, CommandKind::SetSetupStockSource { setup: names[1].clone(), source: StockSource::FromPrevious });
    let before = save(&mut state, "stock-a");
    ask(&mut state, &names[0]);
    let q = state.delete_ask.as_ref().expect("the question");
    assert_eq!(q.takers, [(names[1].clone(), 1)]);
    assert_eq!(q.rows.len(), 3);
    answer(&mut state, true);
    assert_eq!(setup::names(&state.world), [names[1].clone()]);
    run(&mut state, CommandKind::Undo);
    assert_eq!(save(&mut state, "stock-b"), before);
}

/// A folder and a pause row of the setup go with it, and come back.
#[test]
fn folders_and_pause_rows_go_and_come_back() {
    let (mut state, names) = document();
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 30.0 };
    let members = ["Face1".to_owned(), "Face2".to_owned()];
    let folder = CreatePatternFolder::new(&state.world, &kind, PatternOrder::default(), &members).expect("folder");
    state.history.execute(&state.world, folder);
    let entry = AddProgramEntry::new(&state.world, AfterOperation::ProgramStop, Some("Face3")).expect("entry");
    state.history.execute(&state.world, entry);
    state.doc_version += 1;
    let before = save(&mut state, "folder-a");
    ask(&mut state, &names[0]);
    let q = state.delete_ask.as_ref().expect("the question");
    assert_eq!(q.rows_phrase(), "3 operations and 1 folder and 1 pause or home row");
    answer(&mut state, true);
    assert_eq!(setup::names(&state.world), [names[1].clone()], "{}", *state.status);
    assert!(camcraft_app::program_entry::sequence(&state.world).iter().all(|(n, _)| n == "Face4"));
    run(&mut state, CommandKind::Undo);
    assert_eq!(save(&mut state, "folder-b"), before);
}

/// The program that posts is the same after a delete and an undo.
#[test]
fn the_posted_program_is_the_same_after_delete_and_undo() {
    let (mut state, names) = document();
    for op in ["Face1", "Face2", "Face3", "Face4"] {
        run(&mut state, CommandKind::GenerateOperation(op.into()));
    }
    let post = |state: &mut State, tag: &str| {
        let path = temp(tag);
        let _ = std::fs::remove_file(&path);
        run(state, CommandKind::PostProgramFile(path.clone()));
        let out = std::fs::read(&path).ok();
        let _ = std::fs::remove_file(&path);
        out
    };
    let first = post(&mut state, "post-a");
    ask(&mut state, &names[0]);
    answer(&mut state, true);
    run(&mut state, CommandKind::Undo);
    let again = post(&mut state, "post-b");
    assert_eq!(first, again, "{}", *state.status);
}
