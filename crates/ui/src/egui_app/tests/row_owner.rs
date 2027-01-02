//! A field of a page belongs to what the page edits: the text that an undo of the keys brings back,
//! and what is said of a wrong number. And no two things of a page have one identity.
//! Gate map: covers ui::egui_app::layout::row_id, ui::egui_app::fields::refused and
//! ui::egui_app::layout::auto_row.
//! Provenance: our own tests over real key events; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{AutoField, OpType, SeedInputs, auto_seed};
use camcraft_app::plasma::{ActionPoint, CornerRule};

use super::*;
use crate::egui_app::layout::short_names::probe;
use crate::egui_app::op_tabs::{SEC_HEIGHTS, SEC_PASSES};
use crate::egui_app::{fields, layout};
use crate::state::SetupPage;

type S = Harness<'static, ShellUi>;
const SIGNAL: &str = "Action point 1 signal";

/// Two plasma operations, "One" with the signal ONE and a corner rule, and "Two" with TWO.
fn plasma() -> S {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 5600.0)).build_ui_state(frame, ShellUi::blank());
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::SetStock { shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 6.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    st.run(CommandKind::LoadBuiltinMachine("Tormach 1300PL".into()));
    st.history.execute(&st.world, AddTool::new(&st.world, "TORCH", camcraft_app::tools::torch_tool(1.5)).expect("a tool"));
    for (name, signal) in [("One", "ONE"), ("Two", "TWO")] {
        let mut params = crate::operations::quick_params(OpType::PlasmaProfile.ordinal());
        let OpParams::PlasmaProfile(p) = &mut params else { panic!("a plasma operation") };
        p.rules.corner = (name == "One").then_some(CornerRule { angle: 100.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: true, dwell: None });
        p.rules.actions = vec![ActionPoint { at: Point2::new(0.0, 0.0), length: 10.0, feed: 1.0, thc_lock: true, signal: Some(signal.into()) }];
        st.history.execute(&st.world, CreateOperation::new(&st.world, name, "TORCH", SrcRef::Stock, params).expect("an operation"));
    }
    // The same keys step the document back too: this step is the one that goes.
    st.history.execute(&st.world, AddTool::new(&st.world, "SPARE", camcraft_app::tools::torch_tool(2.0)).expect("a tool"));
    st.doc_version += 1;
    h.run_steps(2);
    h
}

fn open(h: &mut S, name: &str, tab: usize) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation(name.into()));
    h.run_steps(4);
    assert_eq!(h.state().state.op_ui.name, name, "its page is open");
    h.state_mut().state.op_tab = tab;
    crate::egui_app::op_page::advanced::open_all(&h.ctx);
    for (section, _) in crate::egui_app::op_page::names_of(OpType::PlasmaProfile) {
        h.state_mut().state.op_groups.set_open(OpType::PlasmaProfile, section, true);
    }
    h.run_steps(4);
}

fn text(h: &S, label: &str) -> String {
    h.get_by_role_and_label(Role::TextInput, label).accesskit_node().value().unwrap_or_default()
}

fn undo_keys(h: &mut S, label: &str) {
    h.get_by_role_and_label(Role::TextInput, label).focus();
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
}

#[test]
fn an_undo_of_the_keys_keeps_the_text_of_its_own_operation() {
    for typed in [false, true] {
        let mut h = plasma();
        open(&mut h, "One", SEC_PASSES);
        assert_eq!(text(&h, SIGNAL), "ONE");
        h.get_by_role_and_label(Role::TextInput, SIGNAL).focus();
        h.run_steps(3);
        if typed {
            h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
            h.get_by_role_and_label(Role::TextInput, SIGNAL).type_text("TYPED");
            h.run_steps(3);
        }
        open(&mut h, "Two", SEC_PASSES);
        assert_eq!(text(&h, SIGNAL), "TWO", "typed {typed}");
        undo_keys(&mut h, SIGNAL);
        assert_eq!(text(&h, SIGNAL), "TWO", "typed {typed}: the text of the first one does not come");
    }
}

/// The same text row for each setup and for each document, as the owner of the page names them.
#[test]
fn an_undo_of_the_keys_keeps_the_text_of_its_own_setup_and_document() {
    struct Two {
        st: State,
        texts: [String; 2],
        now: usize,
    }
    type Go = (&'static str, fn(&mut State));
    let go: [Go; 2] = [
        ("another setup", |st| st.run(CommandKind::ActivateSetup(Some("Setup2".into())))),
        ("another document", |st| st.new_document()),
    ];
    for (what, go) in go {
        let mut st = State::new();
        for _ in 0..2 {
            st.run(CommandKind::CreateSetup { name: None, datum_from: None });
        }
        st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
        let two = Two { st, texts: ["ONE".into(), "TWO".into()], now: 0 };
        let mut h = Harness::builder().with_size(Vec2::new(400.0, 200.0)).build_ui_state(
            |ui, t: &mut Two| {
                let owner = crate::egui_app::pages::page_id::of(&t.st);
                fields::owner::owned(ui, &owner, "", |ui| layout::card(ui, |ui| layout::text_row(ui, "Text", &mut t.texts[t.now], "text", 100.0)));
            },
            two,
        );
        h.run_steps(2);
        let field = |h: &mut Harness<'_, Two>| {
            h.get_by_role_and_label(Role::TextInput, "Text").focus();
            h.run_steps(3);
        };
        field(&mut h);
        h.get_by_role_and_label(Role::TextInput, "Text").type_text("X");
        h.run_steps(3);
        go(&mut h.state_mut().st);
        h.state_mut().now = 1;
        h.run_steps(3);
        field(&mut h);
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
        h.run_steps(3);
        assert_eq!(h.state().texts[1], "TWO", "{what}");
    }
}

/// A wrong length is said on the page of the setup and on the page of its stock, by each road, and
/// a right one clears it on both.
#[test]
fn a_refused_number_is_said_on_each_page_that_shows_its_row() {
    const WHY: &str = "Enter a finite number; previous value kept.";
    const LENGTH: &str = "Length (X)";
    let pages = || [UiTarget::Stock, UiTarget::None, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings)];
    for start in 0..3 {
        let mut h = Harness::builder().with_size(Vec2::new(1600.0, 2400.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(2);
        let st = &mut h.state_mut().state;
        st.run(CommandKind::CreateSetup { name: Some("Setup1".into()), datum_from: None });
        st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
        st.run(CommandKind::SetStock { shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 6.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
        st.setup_groups.all = true;
        let show = |h: &mut Harness<'static, ShellUi>, t: UiTarget| {
            crate::actions::target(&mut h.state_mut().state, t);
            h.run_steps(4);
        };
        let type_in = |h: &mut Harness<'static, ShellUi>, text: &str| {
            h.get_by_role_and_label(Role::SpinButton, LENGTH).click();
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
            h.run_steps(1);
            h.event(egui::Event::Text(text.into()));
            h.run_steps(2);
            h.key_press(Key::Enter);
            h.run_steps(4);
        };
        show(&mut h, pages()[start].clone());
        type_in(&mut h, "4x");
        assert!(h.query_by_label(WHY).is_some(), "{start}: it is refused");
        for t in pages() {
            show(&mut h, t.clone());
            assert!(h.query_by_label(WHY).is_some(), "{start}: {t:?} says it");
        }
        type_in(&mut h, "41");
        for t in pages() {
            show(&mut h, t.clone());
            assert!(h.query_by_label(WHY).is_none(), "{start}: {t:?} has a right number");
        }
    }
}

/// Two typed values beside each other have a dot and a way back each, and one that goes back to
/// automatic takes no keys from the other.
#[test]
fn each_typed_value_has_its_own_dot_and_its_own_way_back() {
    for width in [296.0, 160.0] {
        let mut h = Harness::builder().with_size(Vec2::new(width, 400.0)).build_ui_state(
            |ui, v: &mut [Option<f64>; 2]| {
                layout::card(ui, |ui| {
                    for (label, v) in ["Pierce height", "Cut height"].into_iter().zip(v) {
                        layout::auto_opt(ui, label, "Controller", v, "set by the controller", auto_seed(OpType::PlasmaProfile, AutoField::CutHeight, SeedInputs::new()), |ui, v| fields::num(ui, Unit::Millimeters, v));
                    }
                });
            },
            [Some(3.0), Some(1.5)],
        );
        h.run_steps(3);
        let ids: Vec<_> = probe::drawn().ids.iter().map(|(id, _)| *id).collect();
        for (i, id) in ids.iter().enumerate() {
            assert!(!ids[i + 1..].contains(id), "{width}: {id:?} is given two times");
        }
        h.query_all_by_label("Controller").last().expect("the second way back").focus();
        h.run_steps(2);
        assert!(h.query_all_by_label("Controller").last().is_some_and(|n| n.is_focused()), "{width}");
        h.state_mut()[0] = None;
        h.run_steps(3);
        assert!(h.query_all_by_label("Controller").last().is_some_and(|n| n.is_focused()), "{width}: the second one keeps the keys");
    }
}

/// The heights of a plasma operation with both values typed: no identity two times.
#[test]
fn two_typed_heights_of_a_plasma_operation_share_no_identity() {
    let mut h = plasma();
    open(&mut h, "Two", SEC_HEIGHTS);
    if let OpParams::PlasmaProfile(p) = &mut h.state_mut().state.op_ui.params {
        (p.pierce_height, p.cut_height) = (Some(3.0), Some(1.5));
    }
    h.run_steps(4);
    let drawn = probe::drawn();
    assert!(drawn.ids.len() > 4, "{}", drawn.ids.len());
    let mut seen = std::collections::BTreeSet::new();
    for (id, of) in &drawn.ids {
        assert!(seen.insert(id.value()), "{id:?} of {of:?} is given two times");
    }
}
