//! The Stock page of a wire setup speaks a wire man's words: Plate, Round,
//! Solid and Thickness; a plate thinner than the part is refused at its field
//! and in Issues; the conditions of the machine stand in a table with the
//! offset of each. A milling setup keeps Box, Cylinder and From model.
//! Gate map: covers ui::egui_app::stock_page, ui::egui_app::wire_setup_rows, ui::egui_app::edm_conditions_table, ui::egui_app::issues_card::edm_reasons.
//! Provenance: our own tests over our own page.

use camcraft_app::commands::{ActivateSetup, CreateSetup, ImportModel, SetSetupMachine};
use camcraft_app::geometry::{Point3, cube};
use egui_kittest::kittest::Queryable;

use super::*;
use crate::egui_app::issues_card::rows::collect;
use crate::egui_app::test_harness::Harness;

/// A part of 60 x 60 x 12 in Setup1, on the machine `machine`.
fn job(machine: &str) -> State {
    let mut state = State::new();
    let (w, h) = (&state.world, &mut state.history);
    h.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 12.0))));
    h.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    h.execute(w, SetSetupMachine::builtin(w, "Setup1", machine).expect("machine"));
    h.execute(w, ActivateSetup::new(w, Some("Setup1")).expect("active"));
    state.doc_version += 1;
    state
}

fn page(state: State) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(egui::vec2(520.0, 700.0)).build_ui_state(stock_body, state);
    h.run_steps(4);
    h
}

#[test]
fn a_wire_setup_has_plate_round_solid_and_thickness() {
    let h = page(job("Sodick AQ600L"));
    for word in ["Plate", "Round", "Solid"] {
        assert!(h.query_by_label(word).is_some(), "{word}");
    }
    assert!(h.query_by_label("Box").is_none() && h.query_by_label("Cylinder").is_none());
    assert!(h.query_by_label("Thickness").is_some(), "around the model the plate is one Thickness row");
}

#[test]
fn a_milling_setup_keeps_box_cylinder_and_from_model() {
    let h = page(job("Haas DM-1"));
    for word in ["Box", "Cylinder", "From model"] {
        assert!(h.query_by_label(word).is_some(), "{word}");
    }
    assert!(h.query_by_label("Plate").is_none() && h.query_by_label("Thickness").is_none());
}

/// A plate thinner than the part is refused by name and never clamped; one
/// that fits gives the room on top.
#[test]
fn a_plate_thinner_than_the_part_is_refused_and_a_fitting_one_gives_the_top() {
    assert_eq!(plate_top(1.0, 12.0, 0.0), Err(12.0));
    assert_eq!(plate_top(11.9, 12.0, 0.0), Err(12.0));
    assert_eq!(plate_top(20.0, 12.0, 2.0), Ok(6.0));
    assert_eq!(plate_top(12.0, 12.0, 0.0), Ok(0.0));
    assert_eq!(plate_top(f64::NAN, 12.0, 0.0), Err(12.0));
}

#[test]
fn a_refused_thickness_stands_at_the_field_and_in_issues_until_a_fitting_one() {
    let mut state = job("Sodick AQ600L");
    state.stock_ui.thin = Some([1.0, 12.0]);
    let h = page(state);
    assert!(h.query_by_label_contains("At least 12").is_some(), "the line under the field");
    let rows: Vec<String> = collect(h.state()).into_iter().map(|r| r.title().to_owned()).filter(|t| t.contains("thinner than the part")).collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    // A milling setup shows no such row.
    let mut mill = job("Haas DM-1");
    mill.stock_ui.thin = Some([1.0, 12.0]);
    assert!(collect(&mill).iter().all(|r| !r.title().contains("thinner than the part")));
}

#[test]
fn the_conditions_stand_in_a_table_with_the_offset_of_each() {
    let mut h = Harness::builder().with_size(egui::vec2(520.0, 700.0)).build_ui_state(|ui, st: &mut State| super::super::wire_setup_rows::tool_rows(ui, st), job("Sodick AQ600L"));
    h.run_steps(4);
    for head in super::super::edm_conditions_table::HEADS {
        assert!(h.query_by_label(head).is_some(), "{head}");
    }
    assert!(h.query_by_label(super::super::edm_conditions_table::SOURCE).is_some());
}

/// The fix of a thin plate opens the Stock group at the Thickness field.
#[test]
fn the_fix_of_a_thin_plate_says_open_thickness() {
    use crate::egui_app::issues_card::rows::Fix;
    let mut state = job("Sodick AQ600L");
    state.stock_ui.thin = Some([1.0, 12.0]);
    let row = collect(&state).into_iter().find(|r| r.title().contains("thinner than the part")).expect("the row");
    assert!(matches!(&row.fix, Fix::SetupField(_, key) if *key == THICKNESS));
    assert_eq!(row.fix.label(), "Open Thickness");
}

/// The group lines of a wire setup: the plate and its start holes, the wire
/// and the conditions.
#[test]
fn the_group_lines_of_a_wire_setup_say_plate_and_conditions() {
    use crate::egui_app::setup_home::checklist;
    let state = job("Sodick AQ600L");
    let ctx = camcraft_app::setup::active(&state.world);
    let (_, tools) = checklist::tools(&state, ctx.as_deref());
    assert_eq!(tools, "None", "no Wire Contour yet: no wire to name");
    let (_, stock) = checklist::stock(&state, ctx.as_deref());
    assert!(stock == "Not set" || stock.starts_with("plate "), "{stock}");
}
