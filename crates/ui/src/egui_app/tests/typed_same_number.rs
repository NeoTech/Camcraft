//! A number that is typed over itself, key by key in its own row, is a number of the user:
//! on each page the row that took the text names it. A click in a field and out of it is not.
//! Provenance: our own tests; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT as _;

use camcraft_app::operation::origins::{Number, Origin};
use camcraft_app::operation::{KindInfo, seed_for_tool, seed_params};
use camcraft_app::tools::catalog;

use super::super::dialog_tests::{opened_with, page};
use super::super::op_tabs::{SEC_FEEDS, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};
use super::*;

/// The page of a new operation with `tool`, open on the section `tab`.
fn section(kind: &str, tool: &str, tab: usize) -> Harness<'static, State> {
    let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == kind).expect("kind"));
    let its = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
    seed_for_tool(&State::new().world, &mut p, &its);
    let mut st = opened_with(p, tool);
    st.op_tab = tab;
    st.op_groups.show_only(st.op_ui.params.kind(), tab);
    let mut h = page(st);
    crate::egui_app::op_page::advanced::open_all(&h.ctx);
    h.run();
    h
}

/// Apply, with the keys in no field: a command waits for a field that has them.
fn apply(h: &mut Harness<'static, State>) {
    h.ctx.memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
    h.run_steps(3);
    h.state_mut().apply_operation_params("Op");
    h.state_mut().drain_actions();
    h.run_steps(2);
    assert!(h.state().pending.is_empty() && !h.state().has_page_edits(), "{}", *h.state().status);
}

fn origins(h: &Harness<'static, State>) -> camcraft_app::operation::origins::NumberOrigins {
    let st = h.state();
    model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op").origins
}

/// Type the number that stands in the field `row` over itself.
fn again(h: &mut Harness<'static, State>, row: &str) {
    let field = h.get_by_role_and_label(Role::SpinButton, row);
    let text = field.value().expect("a value");
    let number = text.split_whitespace().next().expect("a number").to_owned();
    field.focus();
    h.run_steps(2);
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert!(!h.state().has_page_edits(), "{row}: a look is no edit");
    let field = h.get_by_role_and_label(Role::SpinButton, row);
    field.focus();
    field.type_text(&number);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

/// Each kind with a feed that a tool gives, and each field of its Feeds group that edits it:
/// also one with a name of its own, and the feed per tooth. The fields are found by what
/// they show, so a page with another name for its feed cannot be missed.
#[test]
fn a_feed_typed_over_itself_is_the_users_on_each_page() {
    let mut pages = 0;
    for info in KindInfo::ALL {
        let tools = ["EM-0600-4FL", "BN-0600", "DR-0600", "CM-0600-90"];
        let fits = |tool: &str| {
            let its = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t)?;
            let mut p = seed_params(KindInfo::ALL.iter().position(|k| k.label == info.label)?);
            let mut st = State::new();
            seed_for_tool(&st.world, &mut p, &its);
            st.history.execute(&st.world, camcraft_app::commands::AddTool::new(&st.world, tool, its).ok()?);
            let block = camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
            st.history.execute(&st.world, camcraft_app::commands::SetStock::new(&st.world, block, Default::default()).ok()?);
            let made = camcraft_app::commands::CreateOperation::new(&st.world, "Op", tool, camcraft_app::operation::SrcRef::Stock, p.clone());
            made.is_ok().then_some(p)
        };
        let Some((tool, p)) = tools.iter().find_map(|t| Some((*t, fits(t)?))) else { continue };
        let given = [("feed", Number::Feed, camcraft_app::cutting::feed_of(&p)), ("plunge feed", Number::Plunge, camcraft_app::plunge_feed::plunge_or_drill_feed(&p))];
        for (what, n, value) in given {
            let Some(value) = value else { continue };
            let mut found = 0;
            for fz in [false, true] {
                let mut h = section(info.label, tool, SEC_FEEDS);
                let rows: Vec<String> = h.query_all_by_role(Role::SpinButton).filter(|f| !f.accesskit_node().is_disabled()).filter_map(|f| Some((f.accesskit_node().label()?, f.value()?))).filter(|(label, text)| {
                    let shown = text.split_whitespace().next().and_then(|t| t.parse::<f64>().ok());
                    if fz { label == if n == Number::Feed { "Feed per tooth (fz)" } else { "Plunge fz" } } else { shown == Some(value) && !label.contains("fz") }
                }).map(|(label, _)| label).collect();
                for row in rows {
                    again(&mut h, &row);
                    assert_eq!(h.state().op_ui.marks.of(n), Origin::Typed, "{}, {row}: {what}", info.label);
                    assert_eq!(h.state().op_ui.params, section(info.label, tool, SEC_FEEDS).state().op_ui.params, "{}, {row}", info.label);
                    apply(&mut h);
                    assert_eq!(origins(&h).of(n), Origin::Typed, "{}, {row}", info.label);
                    found += 1;
                    h = section(info.label, tool, SEC_FEEDS);
                }
            }
            assert!(found > 0, "{}: no field shows its {what} {value}", info.label);
        }
        pages += 1;
    }
    assert!(pages >= 25, "{pages} pages");
}

/// The steps: the row that took the text names no number, the field knows its place.
#[test]
fn a_step_typed_over_itself_is_the_users() {
    for (kind, tab, row, n) in [
        ("2D Pocket", SEC_PASSES, "Stepover", Number::Stepover),
        ("2D Pocket", SEC_HEIGHTS, "Stepdown", Number::Stepdown),
        ("2D Contour", SEC_LEADS, "Lead arc radius", Number::Lead),
        ("Face", SEC_PASSES, "Stepover", Number::Stepover),
    ] {
        let mut h = section(kind, "EM-0600-4FL", tab);
        let before = h.state().op_ui.params.clone();
        again(&mut h, row);
        assert!(h.state().has_page_edits() && h.state().op_ui.params == before, "{kind}, {row}");
        apply(&mut h);
        assert_eq!(origins(&h).of(n), Origin::Typed, "{kind}, {row}");
    }
}

/// A field that has the keys, and in which nobody typed, takes the number that an agent
/// gives: leaving it does not put the old one back.
#[test]
fn a_look_in_a_field_puts_no_old_number_back() {
    for (role, row) in [(Role::SpinButton, "Spindle speed"), (Role::SpinButton, "Feed")] {
        let mut h = section("2D Pocket", "EM-1000-4FL", SEC_FEEDS);
        let agent = |h: &mut Harness<'static, State>, rpm: f64, feed: f64| {
            let st = h.state_mut();
            let patch = serde_json::json!({ "spindle_rpm": rpm, "feed": feed });
            st.execute_edit(camcraft_app::commands::EditOperationParams::with_params_patch(&st.world, "Op", &patch).expect("patch"));
            st.sync_ops_ui();
            h.run_steps(3);
        };
        agent(&mut h, 4000.0, 1200.0);
        h.get_by_role_and_label(role, row).focus();
        h.run_steps(2);
        agent(&mut h, 2000.0, 500.0);
        h.key_press(Key::Tab);
        h.run_steps(3);
        assert!(!h.state().has_page_edits(), "{row}");
        assert_eq!((h.state().op_ui.spindle_rpm, camcraft_app::cutting::feed_of(&h.state().op_ui.params)), (Some(2000.0), Some(500.0)), "{row}");
    }
}

/// The speed of its own that the operation has from the suggestion, typed again in its field, is
/// the word of the user. One that he typed before is no edit, and neither is a
/// click in the field.
#[test]
fn the_speed_that_stands_typed_again_is_the_users() {
    let mut h = section("2D Pocket", "EM-1000-4FL", SEC_FEEDS);
    let st = h.state_mut();
    let steel = Some(camcraft_app::tools::WorkMaterial::MildSteel);
    st.execute_edit(camcraft_app::commands::SetStockMaterial::new(&st.world, steel).expect("steel"));
    st.sync_ops_ui();
    h.run_steps(3);
    assert_eq!(h.state().op_ui.spindle_rpm, Some(5889.0), "Vc 185 on 10 mm, of the suggestion");
    assert!(h.query_by_label_contains("suggested values").is_some());
    let field = |h: &mut Harness<'static, State>, text: &str| {
        h.get_by_role_and_label(Role::SpinButton, "Spindle speed").focus();
        h.run_steps(2);
        if text.is_empty() {
            h.key_press(Key::Tab);
        } else {
            h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
            h.run_steps(1);
            h.get_by_role_and_label(Role::SpinButton, "Spindle speed").type_text(text);
            h.key_press(Key::Enter);
        }
        h.run_steps(3);
    };
    field(&mut h, "");
    assert!(!h.state().has_page_edits(), "a look");
    field(&mut h, "5889");
    assert_eq!((h.state().op_ui.spindle_rpm, h.state().has_page_edits()), (Some(5889.0), true));
    apply(&mut h);
    field(&mut h, "5889");
    assert!(!h.state().has_page_edits(), "it is his already");
}

/// A typed surface speed gives a whole speed that does not pass it.
#[test]
fn a_typed_surface_speed_is_rounded_down() {
    let mut h = section("2D Pocket", "EM-1000-4FL", SEC_FEEDS);
    h.state_mut().spindle_as_vc = true;
    h.run_steps(2);
    let field = h.get_by_role_and_label(Role::SpinButton, "Spindle speed");
    field.focus();
    field.type_text("150");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().op_ui.spindle_rpm, Some(4774.0), "Vc 150 on 10 mm is 4774.6 rpm");
    apply(&mut h);
    let st = h.state();
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    assert_eq!(op.spindle_rpm, Some(4774.0), "what the post writes");
}

/// A feed that is typed by key: the plunge feed that nobody typed shows its quarter of it
/// before Apply, in its own field, and a Drill shows one feed.
#[test]
fn the_field_of_the_plunge_feed_follows_the_typed_feed() {
    for (kind, tool, row) in [("2D Pocket", "EM-0600-4FL", "Feed"), ("2D Contour", "EM-0600-4FL", "Feed"), ("Face", "EM-0600-4FL", "Feed"), ("3D Finish", "BN-0600", "Feed"), ("Trochoidal slot", "EM-0600-4FL", "Cutting feed")] {
        let mut h = section(kind, tool, SEC_FEEDS);
        let field = h.get_by_role_and_label(Role::SpinButton, row);
        field.focus();
        field.type_text("203");
        h.key_press(Key::Enter);
        h.run();
        let shows = |h: &Harness<'static, State>, row: &str| h.get_by_role_and_label(Role::SpinButton, row).value().unwrap_or_default();
        assert!(shows(&h, "Plunge feed").starts_with("50"), "{kind}: {}", shows(&h, "Plunge feed"));
        if kind == "Trochoidal slot" {
            assert!(shows(&h, "Return feed").starts_with("406"), "{}", shows(&h, "Return feed"));
        }
        let shown = h.state().op_ui.params.clone();
        apply(&mut h);
        let op = model::find_by_name(&h.state().world, "Op").and_then(|e| model::operation_of(&h.state().world, &e)).expect("op");
        assert_eq!((op.params, op.origins.of(Number::Plunge)), (shown, Origin::Given), "{kind}");
    }
}
