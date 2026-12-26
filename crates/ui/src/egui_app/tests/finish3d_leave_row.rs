//! #8072 slice 2: the "Stock to leave" row of the 3D Finish page. It edits
//! the operation in mm and in inch, undo restores it, and a tool that cannot
//! leave stock shows the refusal and commits nothing.
//! Provenance: our own tests over our own UI; no vendor material.

use crate::egui_app::dialog_tests::page;
use crate::egui_app::issues_card::rows::collect;
use crate::state::{CommandKind, State, UiTarget};
use camcraft_app::commands::{AddTool, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{OpParams, OpType};
use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;
use camcraft_app::{model, tools::catalog};
use egui::accesskit::Role;
use egui::Key;
use crate::egui_app::test_harness::Harness;
use egui_kittest::kittest::Queryable;

const ROW: &str = "Stock to leave";

/// A stored 3D Finish on a 40 mm cube with the catalog tool `tool`, its
/// page open on Passes.
fn opened(tool: &str, unit: Unit) -> (State, String) {
    let mut st = State::new();
    st.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    st.pending.push_back(CommandKind::SetUnits(unit));
    st.drain_actions();
    let def = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog entry");
    st.history.execute(&st.world, AddTool::new(&st.world, tool, def).expect("tool"));
    let cube = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0));
    st.history.execute(&st.world, ImportModel::from_mesh("part", cube));
    st.drain_actions();
    crate::actions::add_operation(&mut st, OpType::Finish3D as usize);
    st.drain_actions();
    let name = "3D Finish1".to_string();
    assert!(model::find_by_name(&st.world, &name).is_some(), "{}", *st.status);
    st.pending.push_back(CommandKind::Select(Some(name.clone())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation(name.clone());
    st.sync_ops_ui();
    st.op_tab = crate::egui_app::op_tabs::SEC_PASSES;
    (st, name)
}

fn leave_of(params: &OpParams) -> f64 {
    match params {
        OpParams::Finish3D { stock_to_leave, .. } => *stock_to_leave,
        _ => panic!("3D Finish parameters"),
    }
}

fn stored(st: &State, name: &str) -> f64 {
    let e = model::find_by_name(&st.world, name).expect("operation");
    leave_of(&model::operation_of(&st.world, &e).expect("operation").params)
}

fn field<'a>(h: &'a Harness<'static, State>) -> egui_kittest::Node<'a> {
    let label = h.get_by_role_and_label(Role::Label, ROW).rect();
    h.query_all_by_role(Role::SpinButton)
        .find(|n| (n.rect().center().y - label.center().y).abs() < 3.0)
        .expect("a number field on the Stock to leave row")
}

fn type_value(h: &mut Harness<'static, State>, text: &str) {
    field(h).click();
    h.run();
    field(h).type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
}

fn apply(h: &mut Harness<'static, State>) {
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run();
    h.state_mut().drain_actions();
    h.run();
}

fn edits_and_undoes(unit: Unit, typed: &str, mm: f64, shown: &str) {
    let (st, name) = opened("BN-0600", unit);
    let mut h = page(st);
    h.run();
    type_value(&mut h, typed);
    assert!((leave_of(&h.state().op_ui.params) - mm).abs() < 1e-9, "draft {}", leave_of(&h.state().op_ui.params));
    assert_eq!(field(&h).value().as_deref(), Some(shown));
    assert_eq!(stored(h.state(), &name), 0.0, "nothing is committed before Apply");
    assert!(h.query_by_label(crate::feedback::APPLY_REFUSED).is_none(), "a ball leaves stock");
    apply(&mut h);
    assert!((stored(h.state(), &name) - mm).abs() < 1e-9, "{}", *h.state().status);
    h.state_mut().pending.push_back(CommandKind::Undo);
    h.state_mut().drain_actions();
    assert_eq!(stored(h.state(), &name), 0.0, "undo restores the value");
}

#[test]
fn the_row_edits_the_stock_to_leave_and_undo_restores_it() {
    edits_and_undoes(Unit::Millimeters, "0.3", 0.3, "0.3 mm");
}

#[test]
fn the_row_reads_and_stores_inches_as_the_document_unit() {
    edits_and_undoes(Unit::Inches, "0.01", 0.254, "0.0100 in");
}

#[test]
fn a_tool_that_cannot_leave_stock_shows_the_refusal_and_commits_nothing() {
    for tool in ["EM-0600-4FL", "BB-0600-R1"] {
        let (st, name) = opened(tool, Unit::Millimeters);
        let mut h = page(st);
        h.run();
        assert!(h.query_by_label(crate::feedback::APPLY_REFUSED).is_none(), "{tool}: unchanged page");
        type_value(&mut h, "0.3");
        assert!(h.query_by_label(crate::feedback::APPLY_REFUSED).is_some(), "{tool}: the page shows the state word");
        let rows = collect(h.state());
        let row = rows.iter().find(|r| r.cause.contains("Apply will be refused")).unwrap_or_else(|| panic!("{tool}: {rows:?}"));
        assert!(row.cause.contains("3D Finish leaves stock with a ball-nose only - set the stock to leave to 0"), "{}", row.cause);
        apply(&mut h);
        assert_eq!(stored(h.state(), &name), 0.0, "{tool}: the command refuses, nothing is committed");
        // The refused field has the focus. Select its text
        // and type 0: the word and the row are gone.
        assert!(field(&h).is_focused(), "{tool}: the refused field takes the focus");
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        h.run_steps(1);
        field(&h).type_text("0");
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(2);
        assert_eq!(leave_of(&h.state().op_ui.params), 0.0, "{tool}: 0 replaces the refused value");
        assert!(h.query_by_label(crate::feedback::APPLY_REFUSED).is_none(), "{tool}");
        assert!(collect(h.state()).iter().all(|r| !r.cause.contains("Apply will be refused")));
    }
}
