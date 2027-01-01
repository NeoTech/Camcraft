//! A list whose longest entry is wider than its pane: each entry is taken by a click on any part
//! of its row, and by the keys, in the narrowest pane as in a wide one. In the whole window, where
//! the list may stand over the view.
//! Gate map: covers ui::egui_app::layout::solidcraft (card_dropdown, card_menu).
//! Provenance: our own tests over real pointer and key events; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::operation::KindInfo;

use super::pane_fold::H;
use super::*;
use crate::egui_app::op_tabs::SEC_HEIGHTS;

fn page(points: f32) -> H {
    let mut h = super::contour_page::contour();
    h.set_size(Vec2::new(1366.0, 3200.0));
    h.state_mut().dock.set_width(&Tab::Properties, points);
    h.run_steps(4);
    h
}

fn lists(h: &H) -> Vec<(String, egui::Pos2)> {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect().expand(3.0);
    h.query_all_by_role(Role::ComboBox)
        .filter(|n| pane.contains(n.rect().center()) && !n.accesskit_node().is_disabled())
        .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect().center()))
        .collect()
}

fn click(h: &mut H, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
}

/// The rows of the list that opens at `at`: their words and places.
fn open(h: &mut H, at: egui::Pos2) -> Vec<(String, egui::Rect)> {
    let all = |h: &H| h.root().children_recursive().filter(|n| matches!(n.accesskit_node().role(), Role::Button | Role::RadioButton | Role::MenuItem | Role::ListBoxOption) && n.accesskit_node().bounding_box().is_some()).map(|n| (format!("{:?}", n.accesskit_node().id()), n.accesskit_node().label().unwrap_or_default(), n.rect())).collect::<Vec<_>>();
    let before: std::collections::BTreeSet<String> = all(h).into_iter().map(|n| n.0).collect();
    click(h, at);
    all(h).into_iter().filter(|n| !before.contains(&n.0) && !n.1.is_empty()).map(|n| (n.1, n.2)).collect()
}

fn shows(h: &H, name: &str, at: egui::Pos2) -> String {
    h.query_all_by_role(Role::ComboBox)
        .filter(|n| n.accesskit_node().label().unwrap_or_default() == name)
        .min_by(|a, b| a.rect().center().distance(at).total_cmp(&b.rect().center().distance(at)))
        .and_then(|n| n.accesskit_node().value())
        .unwrap_or_default()
}

#[test]
fn each_entry_of_a_wide_list_is_taken_in_a_narrow_pane() {
    let _g = snapshot_guard();
    let walk = |part: usize| {
        let mut h = page(160.0);
        let first = h.state().state.op_ui.params.clone();
        let (mut wide, mut lost, mut named) = (0, Vec::new(), Vec::new());
        for (ki, k) in KindInfo::ALL.iter().enumerate().filter(|(i, _)| i % 8 == part) {
            let fresh = crate::operations::retype(&first, ki);
            let kind = fresh.kind();
            let secs: Vec<usize> = crate::egui_app::op_page::names_of(kind).into_iter().map(|(s, _)| s).collect();
            let tabs: Vec<usize> = if crate::op_groups::plan_b(kind) { vec![SEC_HEIGHTS] } else { (0..6).filter(|s| crate::egui_app::op_tabs::has_section(kind, *s)).collect() };
            for tab in tabs {
                let set = |h: &mut H| {
                    let st = &mut h.state_mut().state;
                    st.op_ui.params = fresh.clone();
                    secs.iter().for_each(|s| st.op_groups.set_open(kind, *s, true));
                    st.op_tab = tab;
                    h.run_steps(3);
                };
                set(&mut h);
                for (name, at) in lists(&h) {
                    let rows = open(&mut h, at);
                    h.key_press(Key::Escape);
                    h.run_steps(2);
                    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect().width();
                    if !rows.iter().any(|(_, r)| r.width() > pane) {
                        continue;
                    }
                    wide += 1;
                    named.push(format!("{}: {name}", k.label));
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1366.0, 3200.0));
                    for i in 0..rows.len() {
                        for part in [0.02, 0.5, 0.98] {
                            set(&mut h);
                            let now = open(&mut h, at);
                            let Some((words, r)) = now.get(i) else { lost.push(format!("{}: {name}: no row {i}", k.label)); continue };
                            if !screen.contains_rect(*r) {
                                lost.push(format!("{}: {name}: {words:?} at {r:?} is outside the window", k.label));
                            }
                            click(&mut h, egui::pos2(egui::lerp(r.x_range(), part), r.center().y));
                            let shown = shows(&h, &name, at);
                            if shown != *words {
                                lost.push(format!("{}: {name}: a click at {part} of {words:?} gives {shown:?}", k.label));
                            }
                        }
                        // The keys alone: Enter opens the list, the arrow down goes to the row, Enter takes it.
                        set(&mut h);
                        h.query_all_by_role(Role::ComboBox)
                            .filter(|n| n.accesskit_node().label().unwrap_or_default() == name)
                            .min_by(|a, b| a.rect().center().distance(at).total_cmp(&b.rect().center().distance(at)))
                            .expect("the list")
                            .focus();
                        h.run_steps(2);
                        h.key_press(Key::Enter);
                        h.run_steps(3);
                        let words = rows[i].0.clone();
                        let on_row = |h: &H| h.query_all_by_label(&words).any(|n| n.accesskit_node().role() != Role::ComboBox && n.is_focused());
                        let mut presses = 0;
                        while !on_row(&h) && presses <= rows.len() {
                            h.key_press(Key::ArrowDown);
                            h.run_steps(2);
                            presses += 1;
                        }
                        if !on_row(&h) {
                            lost.push(format!("{}: {name}: the arrow does not come to {words:?}", k.label));
                        }
                        h.key_press(Key::Enter);
                        h.run_steps(3);
                        let shown = shows(&h, &name, at);
                        if shown != words {
                            lost.push(format!("{}: {name}: the keys on {words:?} give {shown:?}", k.label));
                        }
                        // A choice by the keys leaves the list of the kit open.
                        h.key_press(Key::Escape);
                        h.run_steps(3);
                    }
                }
            }
        }
        (wide, lost, named)
    };
    let walks: Vec<_> = (0..8).map(|part| std::thread::Builder::new().stack_size(16 << 20).spawn(move || walk(part)).expect("a thread")).collect();
    let (mut wide, mut lost, mut named) = (0, Vec::new(), Vec::new());
    for w in walks {
        let (n, l, k) = w.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        wide += n;
        lost.extend(l);
        named.extend(k);
    }
    println!("WIDE {wide} lists: {}", named.join(" | "));
    assert!(named.iter().any(|n| n == "Wire Contour: Side"), "{named:?}");
    assert!(lost.is_empty(), "{} of {wide} lists:\n{}", lost.len(), lost.join("\n"));
}
