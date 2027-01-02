//! #10501: the focus and an open list of the Properties pane belong to the
//! operation, setup or document that they were opened for; when a command
//! opens another one, they end so a key or click meant for the old page
//! cannot change the new one.
//! Gate map: covers ui::egui_app::pages, ui::egui_app::op_page, ui::egui_app::layout.
//! Provenance: our own tests over the AccessKit tree and the document; no
//! HSMWorks material involved.

use camcraft_app::commands::CreateOperation;
use camcraft_app::operation::{CoolantMode, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::setup;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::super::*;
use crate::state::{CommandKind, SetupPage, UiTarget};

type H = Harness<'static, ShellUi>;

fn shell(ui: ShellUi) -> H {
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1400.0)).build_ui_state(super::super::frame, ui);
    h.run_steps(2);
    h
}

fn command(h: &mut H, c: CommandKind) {
    h.state_mut().state.pending.push_back(c);
    h.run_steps(1);
}

fn target(h: &mut H, t: UiTarget) {
    crate::actions::target(&mut h.state_mut().state, t);
    h.run_steps(4);
}

fn pane_rect(h: &H) -> egui::Rect {
    h.state().dock.body_of(&Tab::Properties).unwrap_or_else(|| panic!("Properties pane is shown"))
}

fn mount_plasma(h: &mut H) {
    let table = camcraft_app::machine::parse_mch(include_str!("../../../../../assets/machines/tormach-1300pl.mch"))
        .unwrap_or_else(|e| panic!("plasma table: {e}"));
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::EditMachineApply { path: "plasma.mch".into(), machine: Box::new(table) });
    st.pending.push_back(CommandKind::AddTool { name: "Torch".into(), tool: camcraft_app::tools::torch_tool(1.5) });
    st.drain_actions();
}

fn seed_doc_with_stock_and_tool(h: &mut H) {
    let shape = model::find_by_name(&h.state().state.world, "Stock").and_then(|e| model::stock_def_of(&h.state().state.world, &e));
    crate::actions::new_document(&mut h.state_mut().state);
    h.run_steps(2);
    command(h, CommandKind::CreateSetup { name: None, datum_from: None });
    if let Some(shape) = shape {
        command(h, CommandKind::SetStock { shape, pos: [0.0; 3], yaw_deg: 0.0 });
    }
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").unwrap_or_else(|| panic!("catalog tool")).1;
    command(h, CommandKind::AddTool { name: "EM-0600-4FL".into(), tool });
}

fn add_plasma(h: &mut H, name: &str, pierce: f64) {
    let mut params = seed_params(OpType::PlasmaProfile.ordinal());
    if let OpParams::PlasmaProfile(p) = &mut params {
        p.pierce_height = Some(pierce);
    }
    let st = &mut h.state_mut().state;
    let c = CreateOperation::new(&st.world, name, "Torch", SrcRef::Stock, params).unwrap_or_else(|e| panic!("{name}: {e}"));
    st.history.execute(&st.world, c);
    st.doc_version += 1;
}

fn add_contour(h: &mut H, name: &str) {
    let st = &mut h.state_mut().state;
    let c = CreateOperation::new(&st.world, name, "EM-0600-4FL", SrcRef::Stock, seed_params(OpType::Contour.ordinal()))
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    st.history.execute(&st.world, c);
    st.doc_version += 1;
}

fn pierce_height(state: &State, name: &str) -> Option<f64> {
    let e = model::find_by_name(&state.world, name)?;
    match model::operation_of(&state.world, &e)?.params {
        OpParams::PlasmaProfile(p) => p.pierce_height,
        _ => None,
    }
}

fn draft_pierce_height(state: &State) -> Option<f64> {
    match &state.op_ui.params {
        OpParams::PlasmaProfile(p) => p.pierce_height,
        _ => None,
    }
}

fn op_coolant(state: &State, name: &str) -> Option<CoolantMode> {
    let e = model::find_by_name(&state.world, name)?;
    Some(model::operation_of(&state.world, &e)?.coolant)
}

/// Focus the `"Controller"` switch of `"Pierce height"` in the Properties pane.
fn focus_pierce_controller(h: &mut H) {
    let area = pane_rect(h);
    let label_y = h
        .query_all_by_label("Pierce height")
        .find(|n| area.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("Pierce height row"))
        .rect()
        .center()
        .y;
    let ctrl = h
        .query_all_by_role_and_label(Role::CheckBox, "Controller")
        .find(|n| area.contains(n.rect().center()) && (n.rect().top() - 2.0..=n.rect().bottom() + 2.0).contains(&label_y))
        .unwrap_or_else(|| panic!("Controller switch on Pierce height row"));
    ctrl.scroll_to_me();
    h.run_steps(2);
    let label_y = h
        .query_all_by_label("Pierce height")
        .find(|n| area.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("Pierce height row after scroll"))
        .rect()
        .center()
        .y;
    let ctrl = h
        .query_all_by_role_and_label(Role::CheckBox, "Controller")
        .filter(|n| area.contains(n.rect().center()))
        .min_by_key(|n| (n.rect().center().y - label_y).abs().to_bits())
        .unwrap_or_else(|| panic!("Controller switch after scroll"));
    ctrl.focus();
    h.run_steps(2);
    let focused = h
        .query_all_by_role_and_label(Role::CheckBox, "Controller")
        .any(|n| area.contains(n.rect().center()) && n.is_focused());
    assert!(focused, "Controller switch took focus");
}

/// Open a combo box on the row named `row_label` inside the Properties pane and return the position of `option`.
fn open_combo_option(h: &mut H, row_label: &str, option: &str) -> egui::Pos2 {
    let area = pane_rect(h);
    let row = h
        .query_all_by_label(row_label)
        .find(|n| area.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("{row_label} row"));
    row.scroll_to_me();
    h.run_steps(2);
    let row_rect = h
        .query_all_by_label(row_label)
        .find(|n| area.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("{row_label} row after scroll"))
        .rect();
    let combo = h
        .query_all_by_role(Role::ComboBox)
        .find(|n| {
            let c = n.rect().center().y;
            area.contains(n.rect().center()) && c >= row_rect.top() - 2.0 && c <= row_rect.bottom() + 2.0
        })
        .unwrap_or_else(|| panic!("{row_label} combo"));
    combo.click();
    h.run_steps(3);
    h.query_all_by_label(option)
        .find(|n| n.accesskit_node().role() != Role::ComboBox)
        .unwrap_or_else(|| panic!("{option} option in open {row_label} list"))
        .rect()
        .center()
}

fn click_at(h: &mut H, pos: egui::Pos2) {
    h.drag_at(pos);
    h.run_steps(2);
    h.drop_at(pos);
    h.run_steps(3);
}

#[test]
fn focus_on_controller_checkbox_does_not_carry_to_another_operation() {
    let mut h = shell(ShellUi::seeded());
    mount_plasma(&mut h);
    add_plasma(&mut h, "One", 3.0);
    add_plasma(&mut h, "Two", 3.0);
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_HEIGHTS;
    target(&mut h, UiTarget::Operation("One".into()));
    focus_pierce_controller(&mut h);

    target(&mut h, UiTarget::Operation("Two".into()));
    h.key_press(egui::Key::Space);
    h.run_steps(3);

    let st = &h.state().state;
    assert_eq!(draft_pierce_height(st), Some(3.0), "Space meant for One must not clear Two's pierce height");
    assert_eq!(pierce_height(st, "Two"), Some(3.0));
    assert!(!st.has_page_edits(), "Two has no unapplied edit");
}

#[test]
fn open_coolant_list_closes_when_another_operation_opens() {
    let mut h = shell(ShellUi::seeded());
    add_contour(&mut h, "One");
    add_contour(&mut h, "Two");
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_FEEDS;
    target(&mut h, UiTarget::Operation("One".into()));
    let mist_pos = open_combo_option(&mut h, "Coolant", "Mist");

    target(&mut h, UiTarget::Operation("Two".into()));
    assert!(!egui::Popup::is_any_open(&h.ctx), "Coolant list closes on operation switch");
    assert!(h.query_by_label("Mist").is_none(), "Mist option is gone after operation switch");
    click_at(&mut h, mist_pos);

    let st = &h.state().state;
    assert_eq!(st.op_ui.coolant, CoolantMode::Flood, "click meant for One must not set Two's coolant to Mist");
    assert_eq!(op_coolant(st, "Two"), Some(CoolantMode::Flood));
    assert!(!st.has_page_edits(), "Two has no unapplied edit");
}

#[test]
fn open_operation_actions_menu_closes_when_another_operation_opens() {
    let mut h = shell(ShellUi::seeded());
    add_contour(&mut h, "One");
    add_contour(&mut h, "Two");
    target(&mut h, UiTarget::Operation("One".into()));
    let area = pane_rect(&h);
    let menu_btn = h
        .query_all_by_role_and_label(Role::Button, crate::egui_app::op_page::MENU_NAME)
        .find(|n| area.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("Operation actions menu button"));
    menu_btn.click();
    h.run_steps(3);
    assert!(solidcraft_ui_kit::Menu::any_open(&h.ctx), "Operation actions menu opened");

    target(&mut h, UiTarget::Operation("Two".into()));
    assert!(!solidcraft_ui_kit::Menu::any_open(&h.ctx), "Operation actions menu closes on operation switch");
    assert!(!egui::Popup::is_any_open(&h.ctx), "no popup remains open after operation switch");
    assert!(model::find_by_name(&h.state().state.world, "Two").is_some());
}

fn two_setups() -> H {
    let mut h = shell(ShellUi::seeded());
    for _ in 0..2 {
        command(&mut h, CommandKind::CreateSetup { name: None, datum_from: None });
    }
    command(&mut h, CommandKind::ActivateSetup(Some("Setup1".into())));
    h.state_mut().state.setup_groups.all = true;
    h
}

#[test]
fn focus_and_open_list_end_when_switching_setups() {
    // Check box / focus case: focus "Part in spindle" on Setup1, switch to Setup2, press Space.
    let mut h = two_setups();
    target(&mut h, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    let area = pane_rect(&h);
    let checkbox = h
        .query_all_by_label("Part in spindle")
        .find(|n| area.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("Part in spindle header"));
    checkbox.scroll_to_me();
    h.run_steps(2);
    let checkbox = h
        .query_all_by_label("Part in spindle")
        .find(|n| area.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("Part in spindle after scroll"));
    checkbox.focus();
    h.run_steps(2);
    let focused_before = h
        .query_all_by_label("Part in spindle")
        .any(|n| area.contains(n.rect().center()) && n.is_focused());
    assert!(focused_before, "Part in spindle took focus");

    command(&mut h, CommandKind::ActivateSetup(Some("Setup2".into())));
    target(&mut h, UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    assert_eq!(setup::active(&h.state().state.world).as_deref(), Some("Setup2"));
    let focused_after = h
        .query_all_by_label("Part in spindle")
        .any(|n| area.contains(n.rect().center()) && n.is_focused());
    assert!(!focused_after, "focus inside Properties clears when switching setups");
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    assert!(
        camcraft_app::part_in_spindle::of(&h.state().state.world, Some("Setup2")).is_none(),
        "Space meant for Setup1 must not change Setup2"
    );

    // Open list case: open Stock "Size" dropdown on Setup1, switch to Setup2, click saved option position.
    let mut h = two_setups();
    target(&mut h, UiTarget::Stock);
    let fixed_pos = open_combo_option(&mut h, "Size", "Fixed size");
    let before_stock = model::find_by_name(&h.state().state.world, "Stock").and_then(|e| model::stock_def_of(&h.state().state.world, &e));

    command(&mut h, CommandKind::ActivateSetup(Some("Setup2".into())));
    h.run_steps(4);
    assert_eq!(setup::active(&h.state().state.world).as_deref(), Some("Setup2"));
    assert!(!egui::Popup::is_any_open(&h.ctx), "Size dropdown closes when switching setups");
    assert!(h.query_by_label("Fixed size").is_none(), "Fixed size option is gone after switching setups");
    click_at(&mut h, fixed_pos);
    let after_stock = model::find_by_name(&h.state().state.world, "Stock").and_then(|e| model::stock_def_of(&h.state().state.world, &e));
    assert_eq!(after_stock, before_stock, "click meant for Setup1 must not change Setup2 stock");
}

#[test]
fn focus_and_open_list_end_when_switching_documents() {
    // Check box case: two documents both open on PlasmaProfile "One" (pierce height 3.0).
    let mut h = shell(ShellUi::seeded());
    mount_plasma(&mut h);
    add_plasma(&mut h, "One", 3.0);
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_HEIGHTS;
    target(&mut h, UiTarget::Operation("One".into()));
    let doc1 = h.state().state.document_id();
    seed_doc_with_stock_and_tool(&mut h);
    mount_plasma(&mut h);
    add_plasma(&mut h, "One", 3.0);
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_HEIGHTS;
    target(&mut h, UiTarget::Operation("One".into()));
    let doc2 = h.state().state.document_id();
    assert_ne!(doc1, doc2);

    crate::actions::activate_document(&mut h.state_mut().state, doc1);
    h.run_steps(4);
    focus_pierce_controller(&mut h);

    crate::actions::activate_document(&mut h.state_mut().state, doc2);
    h.run_steps(2);
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    assert_eq!(draft_pierce_height(&h.state().state), Some(3.0), "Space meant for doc1 must not clear doc2's pierce height");
    assert_eq!(pierce_height(&h.state().state, "One"), Some(3.0));
    assert!(!h.state().state.has_page_edits(), "doc2 has no unapplied edit");

    // Open list case: two documents both open on Contour "One" (coolant Flood).
    let mut h = shell(ShellUi::seeded());
    add_contour(&mut h, "One");
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_FEEDS;
    target(&mut h, UiTarget::Operation("One".into()));
    let doc1 = h.state().state.document_id();
    seed_doc_with_stock_and_tool(&mut h);
    add_contour(&mut h, "One");
    h.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_FEEDS;
    target(&mut h, UiTarget::Operation("One".into()));
    let doc2 = h.state().state.document_id();

    crate::actions::activate_document(&mut h.state_mut().state, doc1);
    h.run_steps(4);
    let mist_pos = open_combo_option(&mut h, "Coolant", "Mist");

    crate::actions::activate_document(&mut h.state_mut().state, doc2);
    h.run_steps(2);
    assert!(!egui::Popup::is_any_open(&h.ctx), "Coolant list closes when switching documents");
    assert!(h.query_by_label("Mist").is_none(), "Mist option is gone after switching documents");
    click_at(&mut h, mist_pos);
    assert_eq!(h.state().state.op_ui.coolant, CoolantMode::Flood, "click meant for doc1 must not set doc2's coolant to Mist");
    assert_eq!(op_coolant(&h.state().state, "One"), Some(CoolantMode::Flood));
    assert!(!h.state().state.has_page_edits(), "doc2 has no unapplied edit");
}
