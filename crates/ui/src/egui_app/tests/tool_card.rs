//! The Tool group of the operation page as its owner approved it: one block in one order,
//! the line with the number of the tool, and the rest of the cutting data in a part that
//! folds; what is said, is said one time.
//! Gate map: covers ui::egui_app::op_page (tool_card), ui::egui_app::feeds_page and
//! ui::egui_app::layout (card_facts).
//! Provenance: our own page law; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::commands::{AddTool, CreateOperation, SetStockMaterial, SetToolNumber};
use camcraft_app::operation::{KindInfo, seed_for_tool, seed_params};
use camcraft_app::tools::{WorkMaterial, catalog};

use super::super::super::op_tabs::SEC_FEEDS;
use super::super::structural::painted;
use super::*;

type H = Harness<'static, ShellUi>;

/// The page of a new operation of `kind` with the shipped tool `tool`, in mild steel.
fn card(kind: &str, tool: &str) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1400.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    let src = model::find_by_name(&st.world, "Contour1").and_then(|e| model::operation_of(&st.world, &e)).expect("op").src;
    st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(WorkMaterial::MildSteel)).expect("steel"));
    let its = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
    if model::find_by_name(&st.world, tool).is_none() {
        st.history.execute(&st.world, AddTool::new(&st.world, tool, its.clone()).expect("tool"));
    }
    let mut p = seed_params(KindInfo::ALL.iter().position(|i| i.label == kind).expect("kind"));
    seed_for_tool(&st.world, &mut p, &its);
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Op", tool, src, p).expect("operation"));
    st.doc_version += 1;
    crate::actions::target(st, UiTarget::Operation("Op".into()));
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    st.op_tab = SEC_FEEDS;
    st.op_groups.show_only(st.op_ui.params.kind(), SEC_FEEDS);
    h.run_steps(4);
    h
}

/// The place of the text `words` in the Properties pane.
fn row(h: &H, words: &str) -> egui::Pos2 {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect();
    let found = painted(h).into_iter().find(|(t, r)| t == words && pane.contains(*r));
    found.unwrap_or_else(|| panic!("no '{words}' in {:?}", painted(h).iter().map(|t| &t.0).collect::<Vec<_>>())).1
}

/// The coarse order of the block, and what follows it.
#[test]
fn layout_page_tool_card() {
    let mill = ["= T1 \u{b7} flat end mill \u{d8}10.000", "Choose from library\u{2026}", "Spindle speed", "Coolant", "Feed", "Cutting data", "Tool material", "Flutes"];
    let drill = ["= T1 \u{b7} drill \u{d8}6.000 \u{b7} 118\u{b0}", "Choose from library\u{2026}", "Spindle speed", "Feed", "Coolant", "Cutting data", "Tool material", "Flutes"];
    for (kind, tool, rows) in [("Face", "EM-1000-4FL", mill), ("2D Contour", "EM-1000-4FL", mill), ("2D Pocket", "EM-1000-4FL", mill), ("Drill", "DR-0600", drill)] {
        let mut h = card(kind, tool);
        // The number is the document's; the seed has a tool of its own.
        let n = camcraft_app::tool_numbers::number_of(&h.state().state.world, tool).expect("a number");
        h.run_steps(1);
        let tops: Vec<f32> = rows.iter().map(|r| row(&h, &r.replace("T1", &format!("T{n}"))).y).collect();
        assert!(tops.windows(2).all(|w| w[0] < w[1]), "{kind}: {rows:?} at {tops:?}");
    }
}

/// The line has the number of the program, and none where the post would refuse it.
#[test]
fn the_line_of_the_tool_has_the_number_of_the_program_or_none() {
    let mut h = card("2D Contour", "EM-1000-4FL");
    let st = &mut h.state_mut().state;
    st.history.execute(&st.world, SetToolNumber::new(&st.world, "EM-1000-4FL", Some(37)).expect("number"));
    st.doc_version += 1;
    h.run_steps(3);
    assert!(h.query_by_label("= T37 \u{b7} flat end mill \u{d8}10.000").is_some());
    let st = &mut h.state_mut().state;
    let small = camcraft_app::machine::Machine { model: "Small".into(), kind: Some("mill".into()), max_tool_number: Some(20), ..Default::default() };
    st.history.execute(&st.world, camcraft_app::commands::LoadMachine::new(&st.world, "small.mch".into(), Some(small)).expect("machine"));
    st.doc_version += 1;
    h.run_steps(3);
    assert!(h.query_by_label("= flat end mill \u{d8}10.000").is_some() && h.query_by_label_contains("T37").is_none());
}

/// The warning says that the suggestion runs: the line below does not say it again. When the
/// numbers differ it is there.
#[test]
fn the_suggestion_is_said_one_time() {
    let mut h = card("2D Contour", "EM-1000-4FL");
    assert_eq!(h.query_all_by_label_contains("The suggestion runs: S5889 F1413").count(), 1);
    assert!(h.query_by_label_contains("Suggested S").is_none());
    h.state_mut().state.put_speed_in_draft(Some(3000.0));
    h.run_steps(3);
    assert!(h.query_by_label_contains("Suggested S5889").is_some());
    assert_eq!(h.query_all_by_role_and_label(Role::Button, "Use suggestion").count(), 1);
}

/// The rest of the cutting data folds, and its header says what the suggestion is.
#[test]
fn the_cutting_data_folds_and_its_header_has_the_suggestion() {
    let mut h = card("2D Contour", "EM-1000-4FL");
    let header = |h: &H| h.get_by_role_and_label(Role::Button, "Cutting data").accesskit_node().description().unwrap_or_default();
    assert_eq!(header(&h), "the suggestion for mild steel");
    assert!(h.query_by_role_and_label(Role::ComboBox, "Flutes").is_some());
    h.get_by_role_and_label(Role::Button, "Cutting data").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::ComboBox, "Flutes").is_none());
    assert!(h.query_by_role_and_label(Role::SpinButton, "Spindle speed").is_some(), "the block stays");
    h.state_mut().state.put_speed_in_draft(Some(3000.0));
    h.run_steps(3);
    assert_eq!(header(&h), "suggests S5889 \u{b7} F1413 mm/min");
    h.get_by_role_and_label(Role::Button, "Cutting data").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::ComboBox, "Flutes").is_some());
}

/// The flutes are a fact of the tool: the row says how many operations an edit changes.
#[test]
fn the_flutes_say_how_many_operations_they_change() {
    let mut h = card("2D Contour", "EM-1000-4FL");
    assert!(h.query_by_label_contains("changes ").is_none(), "this one alone");
    let st = &mut h.state_mut().state;
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Op2", "EM-1000-4FL", op.src, op.params).expect("second"));
    st.doc_version += 1;
    h.run_steps(3);
    assert!(h.query_by_label("changes 2 operations").is_some());
}

/// A whole feed has no decimals and one with a fraction shows it; a Drill has the feed per
/// revolution beside its feed, at the speed of the page.
#[test]
fn a_feed_reads_as_a_machinist_writes_it() {
    let feed = |h: &H| h.get_by_role_and_label(Role::SpinButton, "Feed").value().unwrap_or_default();
    let mut h = card("2D Contour", "EM-1000-4FL");
    assert_eq!(feed(&h), "1413 mm/min");
    h.state_mut().state.op_ui.feed_by_user("feed", 120.5);
    h.run_steps(3);
    assert_eq!(feed(&h), "120.5 mm/min");
    let mut h = card("Drill", "DR-0600");
    assert_eq!(feed(&h), "620 mm/min");
    assert!(h.query_by_label("0.083 mm/rev").is_some(), "620 at 7500 rpm");
    h.state_mut().state.put_speed_in_draft(Some(5000.0));
    h.run_steps(3);
    let page = &h.state().state;
    let now = camcraft_app::cutting_hole::hole_feed(page.op_ui.params()).expect("a feed");
    assert!(h.query_by_label(&format!("{:.3} mm/rev", now / 5000.0)).is_some(), "{now} at 5000 rpm");
}

/// "T2 EM-1000-4FL · S 5889 · F 1413 · Flood" stands on the folded line;
/// with little room the words go from the right, and T, S and F stay.
#[test]
fn the_tool_header_says_t_s_and_f() {
    let line = "T2 EM-1000-4FL \u{b7} S 5889 \u{b7} F 1413 \u{b7} Flood";
    let short = crate::egui_app::op_page::short_tool(line);
    assert_eq!(short, ["T2 EM-1000-4FL \u{b7} S 5889 \u{b7} F 1413", "T2 \u{b7} S 5889 \u{b7} F 1413"]);
    assert_eq!(crate::egui_app::op_page::short_tool("no tool \u{b7} F 100 \u{b7} Off"), ["no tool \u{b7} F 100"], "no number, no short form of it");

    let mut h = card("2D Contour", "EM-1000-4FL");
    let st = &mut h.state_mut().state;
    st.op_groups.fold_all(st.op_ui.params.kind(), SEC_FEEDS);
    h.run_steps(3);
    let st = &h.state().state;
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    let tool = model::find_by_name(&st.world, &op.tool).and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
    let t = camcraft_app::tool_numbers::shown_in(&st.world, op.setup.as_deref(), &op.tool).expect("a number");
    let s = format!("S {:.0}", camcraft_app::posting::posted_rpm_in(&st.world, &op, &tool));
    let words: Vec<String> = painted(&h).into_iter().map(|(w, _)| w).collect();
    let head = words.iter().find(|w| w.starts_with(&format!("T{t} ")) && w.contains(&s)).unwrap_or_else(|| panic!("no T{t} and {s} in {words:?}"));
    assert!(head.contains("F "), "{head}");
}
