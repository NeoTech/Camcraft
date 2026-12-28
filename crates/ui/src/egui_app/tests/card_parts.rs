//! What the card layout does on a page: a height is a titled part with From and Offset and
//! its Z inside the field, both densities have the same controls and the choice is kept,
//! and long words of a check box stand whole and switch it.
//! Gate map: covers ui::egui_app::layout (card, card_parts, card_facts),
//! ui::egui_app::heights_page and ui::egui_app::browser_pane (the switch).
//! Provenance: our own page law; no vendor material.

use std::collections::BTreeSet;

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::pane_fold::H;
use super::structural::painted;
use super::*;
use crate::egui_app::fields::numeric::at_least;
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_HEIGHTS};

const KIND: camcraft_app::operation::OpType = camcraft_app::operation::OpType::Contour;

/// The seed's Contour in a window that holds each group.
fn contour() -> H {
    let mut h = super::contour_page::contour();
    h.set_size(Vec2::new(1366.0, 2600.0));
    h.run_steps(3);
    h
}

fn open_only(h: &mut H, sec: usize) {
    h.state_mut().state.op_groups.show_only(KIND, sec);
    h.state_mut().state.op_tab = sec;
    h.run_steps(3);
}

/// The texts of the Properties pane, as they are painted.
fn words(h: &H) -> Vec<String> {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect();
    painted(h).into_iter().filter(|(_, at)| pane.contains(*at)).map(|(t, _)| t).collect()
}

/// The controls of the Properties pane by role and name.
fn controls(h: &H) -> BTreeSet<String> {
    let roles = [Role::SpinButton, Role::Button, Role::ComboBox, Role::CheckBox, Role::Link, Role::TextInput];
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    pane.children_recursive().filter(|n| roles.contains(&n.accesskit_node().role())).map(|n| format!("{:?} {}", n.accesskit_node().role(), n.accesskit_node().label().unwrap_or_default())).collect()
}

/// One name for one thing: a Pocket shows the short names of a Contour, and keeps the whole
/// names for a screen reader and for a refusal that opens the field.
#[test]
fn a_height_has_the_same_short_name_on_each_kind() {
    let mut h = contour();
    let ki = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("the kind");
    let pocket = crate::operations::retype(&h.state().state.op_ui.params.clone(), ki);
    let kind = pocket.kind();
    h.state_mut().state.op_ui.params = pocket;
    h.run_steps(3);
    h.state_mut().state.op_groups.show_only(kind, SEC_HEIGHTS);
    h.run_steps(3);
    let shown = words(&h);
    for (short, whole) in [("Clearance", "Clearance Z"), ("Top", "Top Z"), ("Bottom", "Bottom Z")] {
        assert!(shown.iter().any(|t| t == short), "{short}: {shown:?}");
        assert!(!shown.iter().any(|t| t == whole), "{whole} is not painted: {shown:?}");
        assert!(h.query_by_role_and_label(Role::Button, whole).is_some(), "{whole} is read");
    }
    // A Face says the same names in its rows.
    let ki = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Face").expect("the kind");
    let mut face = crate::operations::retype(&h.state().state.op_ui.params.clone(), ki);
    let camcraft_app::operation::OpParams::Face { top_z, stepdown, .. } = &mut face else { panic!("a face") };
    *top_z = Some(camcraft_app::operation::Height::fixed(10.0));
    *stepdown = Some(1.0);
    let kind = face.kind();
    h.state_mut().state.op_ui.params = face;
    h.run_steps(3);
    h.state_mut().state.op_groups.show_only(kind, SEC_HEIGHTS);
    h.run_steps(3);
    let shown = words(&h);
    for name in ["Clearance", "Cut", "Stage down to Cut", "Set Top", "Top (first cut level)"] {
        assert!(shown.iter().any(|t| t == name), "{name}: {shown:?}");
    }
}

#[test]
fn a_height_is_a_part_with_from_and_offset_and_its_z_in_the_field() {
    let mut h = contour();
    open_only(&mut h, SEC_HEIGHTS);
    let shown = words(&h);
    for part in ["Clearance", "Top", "Bottom", "Levels"] {
        assert!(shown.iter().any(|t| t == part), "{part} in sentence case: {shown:?}");
    }
    let parts = 4; // with the Retract behind "Advanced"
    assert_eq!(h.query_all_by_role_and_label(Role::ComboBox, "From").count(), parts);
    assert_eq!(h.query_all_by_role_and_label(Role::SpinButton, "Offset").count(), parts);
    assert!(shown.iter().filter(|t| t.starts_with("Z ")).count() >= parts, "the Z of each height: {shown:?}");
    // The word of the whole line is the help of the row; a fold hides the rows only.
    let before = h.state().state.op_ui.params.clone();
    h.get_by_role_and_label(Role::Button, "Clearance").click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_role_and_label(Role::ComboBox, "From").count(), parts - 1);
    assert_eq!(h.state().state.op_ui.params, before, "a fold changes nothing");
}

#[test]
fn both_densities_have_the_same_controls() {
    let mut h = contour();
    for sec in [SEC_FEEDS, SEC_HEIGHTS] {
        h.state_mut().state.op_groups.set_open(KIND, sec, true);
    }
    h.run_steps(3);
    let tops = |h: &H| h.query_all_by_role_and_label(Role::SpinButton, "Offset").next().map(|n| n.rect().height()).unwrap_or_default();
    let (low, was) = (tops(&h), controls(&h));
    h.state_mut().state.session_prefs.library.comfortable_rows = true;
    h.run_steps(3);
    // One height line under the field needs more room: open the groups again.
    for sec in [SEC_FEEDS, SEC_HEIGHTS] {
        h.state_mut().state.op_groups.set_open(KIND, sec, true);
    }
    h.run_steps(3);
    assert_eq!(controls(&h), was, "a density takes no control away");
    assert!(tops(&h) > low + 1.0, "the rows are taller: {} and {low}", tops(&h));
    assert!(words(&h).iter().any(|t| t.contains("Z ") && t.contains(" in ")), "the Z has its own line there");
}

#[test]
fn the_view_menu_has_the_switch_of_the_rows() {
    let mut h = shell_harness();
    h.run();
    for on in [true, false] {
        open_view_menu(&mut h);
        h.get_by_label("Comfortable rows").click();
        h.run_steps(2);
        assert_eq!(h.state().state.session_prefs.library.comfortable_rows, on);
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
    }
}

#[test]
fn long_words_of_a_check_box_stand_whole_and_switch_it() {
    let words = "Override the hole floors of the drawing";
    let mut h = Harness::builder().with_size(Vec2::new(300.0, 200.0)).build_ui_state(
        |ui, on: &mut bool| {
            crate::egui_app::layout::card(ui, |ui| crate::egui_app::layout::check_row(ui, "Override the hole floors of the drawing", on));
        },
        false,
    );
    h.run_steps(3);
    let r = h.get_by_role_and_label(Role::CheckBox, words).rect();
    assert!(r.left() > 100.0, "the box stands in the field column: {r:?}");
    let text = super::card_walk::texts(&h).into_iter().find(|t| t.words == words).expect("the words are whole").at;
    assert!(text.left() > r.right(), "the words follow the box");
    let at = text.center();
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
    assert!(*h.state(), "a click on the words switches the box");
    h.get_by_role_and_label(Role::CheckBox, words).click();
    h.run_steps(2);
    assert!(!*h.state(), "and a click on the box switches it back");
}

#[test]
fn a_length_has_three_decimals_and_more_only_where_it_has_more() {
    for (n, text) in [(25.0, "25.000"), (0.0125, "0.0125"), (1.0 / 3.0, "0.333"), (-5.0, "-5.000"), (-0.000_000_000_1, "0.000"), (0.0, "0.000")] {
        assert_eq!(at_least(n, 3), text);
    }
}

/// The words of each header start at one place, and the end of a header's line is the end of
/// the fields; with "Comfortable rows" the rows and the gaps are larger.
#[test]
fn the_headers_stand_in_one_line_with_the_fields() {
    let mut h = contour();
    let mut pitch = Vec::new();
    for tall in [false, true] {
        h.state_mut().state.session_prefs.library.comfortable_rows = tall;
        open_only(&mut h, SEC_HEIGHTS);
        h.run_steps(2);
        let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect();
        let drawn: Vec<_> = super::card_walk::texts(&h).into_iter().filter(|t| pane.contains(t.at.center())).collect();
        let left = |words: &str| drawn.iter().find(|t| t.words == words).unwrap_or_else(|| panic!("no {words}")).at.left();
        let first = left("Heights");
        for words in ["Tool", "Passes", "Clearance", "Bottom", "Levels", "Advanced"] {
            assert!((left(words) - first).abs() < 1.5, "{words} at {} and Heights at {first}", left(words));
        }
        let field = |n: usize| h.query_all_by_role_and_label(Role::SpinButton, "Offset").nth(n).expect("an offset").rect();
        let end = drawn.iter().filter(|t| t.words.starts_with("Clearance ")).map(|t| t.at.right()).fold(0.0, f32::max);
        assert!((end - field(0).right()).abs() < 2.0, "the line of the header ends at {end}, the field at {}", field(0).right());
        let from = h.query_all_by_role_and_label(Role::ComboBox, "From").next().expect("from").rect();
        pitch.push(field(0).top() - from.top());
    }
    assert_eq!(pitch, [24.0, 32.0], "a row and its gap");
}

/// A label is at most 16 characters and has its room in the column. The help of the row and a
/// screen reader have the whole name.
#[test]
fn a_long_label_has_a_short_name_and_keeps_the_whole_one() {
    use crate::egui_app::layout;
    let all = layout::short_names::all();
    assert!(all.windows(2).all(|w| w[0].0 < w[1].0), "the list is sorted by the whole name");
    for (whole, short) in all {
        assert!(short.chars().count() <= 16 && !short.contains('('), "{whole}: {short}");
    }
    let mut h: Harness<'static, f64> = Harness::builder().with_size(Vec2::new(320.0, 3000.0)).build_ui_state(
        move |ui, v: &mut f64| {
            layout::card(ui, |ui| {
                for (whole, _) in all {
                    layout::prop_row(ui, whole, |ui| crate::egui_app::fields::num_at(ui, camcraft_app::units::Unit::Millimeters, v));
                }
            });
        },
        1.0,
    );
    h.run_steps(3);
    let rows = layout::short_names::probe::rows();
    assert_eq!(rows.len(), all.len());
    assert!(rows.iter().all(|(_, x)| (x - rows[0].1).abs() < 0.1), "one place for the fields: {rows:?}");
    let shown: Vec<String> = super::card_walk::texts(&h).into_iter().map(|t| t.words).collect();
    for (whole, short) in all {
        assert!(shown.iter().any(|t| t == short), "{short} is painted");
        assert!(h.query_by_role_and_label(Role::SpinButton, whole).is_some(), "the field is named {whole}");
        let label = h.get_by_role_and_label(Role::Label, whole);
        assert!(label.accesskit_node().description().is_some_and(|d| d.contains(whole)), "the help of {short} starts with {whole}");
    }
}
