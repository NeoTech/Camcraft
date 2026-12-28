//! The user's own parallels on the vise of the Setup page, in "Add accessory…" and in the
//! Workholding window: one choice, one undo step, at 1366 x 768.
//! Provenance: our own tests.

use egui::accesskit::Role;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, CreateSetup, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::super::vise_card::ABOVE;
use super::*;
use crate::setup_groups::HomeGroup;
use crate::state::{FixtureLibDialog, SetupPage};

type H = Harness<'static, ShellUi>;

/// Click the value field labelled `label`, type `text` and press Enter.
fn type_into(h: &mut H, label: &str, text: &str) {
    h.query_all_by_role_and_label(Role::SpinButton, label).last().unwrap_or_else(|| panic!("no {label}")).scroll_to_me();
    h.run_steps(3);
    h.query_all_by_role_and_label(Role::SpinButton, label).last().expect("the field").click();
    h.run_steps(2);
    // A field that had the focus already keeps its cursor on a click: take all of it.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.query_all_by(|n| n.is_focused()).next().unwrap_or_else(|| panic!("{label} took no focus")).type_text(text);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
}

/// A 64 x 53.72 x 29 stock in a 150 mm vise, on parallels or on the floor of the vise.
fn held_page(dy: f64, raised: bool) -> H {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    st.fixture_lib_dir = Some(std::env::temp_dir().join(format!("camcraft-empty-parallels-{}", std::process::id())));
    st.history.execute(&st.world, CreateSetup::new(&st.world, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(-32.0, -26.86, -7.0), ..Default::default() };
    let stock = SetStock::new(&st.world, StockShape::Box { dx: 64.0, dy, dz: 29.0 }, at).expect("stock");
    st.history.execute(&st.world, stock);
    st.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    st.drain_actions();
    let Some(FixtureLibDialog::Vise(d)) = &st.fixture_lib else { panic!("the vise dialog") };
    let place = super::super::fixture_vise_dialog::place_command(d);
    st.pending.push_back(place);
    st.drain_actions();
    if raised {
        let vise = camcraft_app::fixture::tagged(&st.world, Some("Setup1")).into_iter().next().map(|(n, _)| n).expect("the vise");
        let params = Accessory::default_of("parallels").expect("parallels");
        let placement = AccessoryPlacement::UnderStockInVise { vise, above: 5.0 };
        st.pending.push_back(CommandKind::InsertAccessory { setup: Some("Setup1".into()), params, placement });
    }
    st.drain_actions();
    st.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Settings);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).with_pixels_per_point(1.0).build_ui_state(frame, sh);
    h.run_steps(3);
    for g in [HomeGroup::Stock, HomeGroup::Workholding] {
        h.state_mut().state.setup_groups.set_open(g, true);
        h.run_steps(3);
    }
    h
}

#[test]
fn own_parallels_are_offered_on_the_vise_without_an_edit() {
    let mut h = held_page(53.72, false);
    let done = h.state().state.history.done_len();
    let card = h.state().dock.rect_of(&Tab::Properties).expect("the Properties card");
    let row = h.get_by_role_and_label(Role::ComboBox, "Parallels").rect();
    assert!(card.contains_rect(row), "Parallels {row:?} outside Properties {card:?}");
    h.run_steps(3);
    assert_eq!(done, h.state().state.history.done_len());
}

fn parallel_list(h: &mut H) {
    h.get_by_role_and_label(Role::ComboBox, "Parallels").click();
    h.run_steps(4);
}

fn pick(h: &mut H, label: &str) {
    let lowest = |h: &H| h.query_all_by_label(label)
        .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
        .unwrap_or_else(|| panic!("no {label}")).rect().center();
    h.query_all_by_label(label)
        .max_by(|a, b| a.rect().bottom().total_cmp(&b.rect().bottom()))
        .unwrap_or_else(|| panic!("no {label}")).scroll_to_me();
    h.run_steps(3);
    let at = lowest(h);
    super::machines_pane::click_steps(h, at);
    h.run_steps(5);
}

fn held_pair(h: &H) -> (f64, f64, bool) {
    let st = &h.state().state;
    let stack = camcraft_app::fixture_library::capture(&st.world, Some("Setup1")).expect("setup");
    let Some(Accessory::Parallels { height, thickness, .. }) = stack.parallels else {
        panic!("no parallels: {}", st.status);
    };
    (height, thickness, stack.fixed_parallels)
}

#[test]
fn own_parallels_one_undo_for_selection_none_or_matching_above() {
    use egui_kittest::kittest::NodeT;
    let mut h = held_page(53.72, false);
    let before = h.state().state.history.done_len();
    parallel_list(&mut h);
    let menu = super::structural::painted(&h);
    for result in ["0.000 above the jaws", "2.000 above the jaws"] {
        assert!(menu.iter().any(|(text, _)| text == result), "missing {result}");
    }
    let tall = h.get_by_label_contains("45 mm · higher than the jaws hold");
    assert!(tall.accesskit_node().is_disabled());
    pick(&mut h, "16 mm 0.000 above the jaws");
    assert_eq!(held_pair(&h), (16., 8., true));
    assert_eq!(h.state().state.history.done_len(), before + 1);
    parallel_list(&mut h);
    pick(&mut h, "None");
    assert_eq!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).len(), 1);
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(held_pair(&h), (16., 8., true));
    type_into(&mut h, ABOVE, "2.005");
    assert_eq!(held_pair(&h), (18., 8., true));
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(held_pair(&h), (16., 8., true));
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).len(), 1);
}

#[test]
fn own_parallels_both_nearest_buttons_place_a_pair_and_undo_to_the_typed_height() {
    let mut h = held_page(53.72, false);
    type_into(&mut h, ABOVE, "1");
    let typed = held_pair(&h);
    assert_eq!((typed.0, typed.2), (17., false));
    let card = h.state().dock.rect_of(&Tab::Properties).expect("the Properties card");
    for (label, height) in [("16 mm: 0.000 above the jaws", 16.), ("18 mm: 2.000 above the jaws", 18.)] {
        let button = h.get_by_label(label).rect();
        assert!(card.contains_rect(button), "{label} at {button:?}, card {card:?}");
        pick(&mut h, label);
        assert_eq!(held_pair(&h), (height, 8., true));
        h.state_mut().state.run(CommandKind::Undo);
        h.run_steps(4);
        assert_eq!(held_pair(&h), typed);
    }
}

#[test]
fn own_parallels_editor_in_inches_preserves_unedited_millimetres() {
    use camcraft_app::fixture_library::{library_path, load_library, starter_parallels};
    let mut h = held_page(53.72, false);
    let dir = std::env::temp_dir().join(format!("camcraft-parallel-editor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    h.state_mut().state.fixture_lib_dir = Some(dir.clone());
    h.state_mut().state.run(CommandKind::SetUnits(Unit::Inches));
    h.run_steps(4);
    let before = h.state().state.history.done_len();
    parallel_list(&mut h);
    pick(&mut h, "Example set, change it to yours");
    pick(&mut h, "Cancel");
    assert_eq!(h.state().state.history.done_len(), before);
    assert!(!library_path(&dir).exists());
    parallel_list(&mut h);
    pick(&mut h, "Edit my parallels…");
    assert!(h.query_by_label_contains("Dimensions (in)").is_some());
    pick(&mut h, "Add");
    pick(&mut h, "Save");
    assert!(h.query_by_label_contains("Enter a number").is_some(), "a blank height is refused");
    assert!(!library_path(&dir).exists());
    h.query_all_by_label("Remove").last().expect("last row").scroll_to_me();
    h.run_steps(4);
    let remove = h.query_all_by_label("Remove").last().expect("last row").rect();
    assert!(remove.height() <= 30., "Remove wraps onto two lines at {remove:?}");
    h.query_all_by_label("Remove").last().expect("last row").click();
    h.run_steps(4);
    pick(&mut h, "Save");
    let lib = load_library(&library_path(&dir)).expect("saved");
    assert_eq!(lib.parallels, Some(starter_parallels()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn own_parallels_same_choice_through_dialog_and_workholding() {
    use crate::egui_app::workholding_window::{add, rows::{Entry, What}};
    use camcraft_app::fixture_library::ItemKind;
    let mut h = held_page(53.72, false);
    for direct in [true, false] {
        let before = h.state().state.history.done_len();
        h.state_mut().state.run(CommandKind::AccessoryDialog("Setup1".into()));
        h.run_steps(5);
        let field = |h: &H| h.query_all_by_role_and_label(Role::ComboBox, "Parallels")
            .find(|f| f.rect().left() < h.state().dock.rect_of(&Tab::Properties).expect("card").left())
            .expect("choice in Add accessory").rect().center();
        if direct {
            let at = field(&h);
            super::machines_pane::click_steps(&mut h, at);
            pick(&mut h, "16 mm 0.000 above the jaws");
        } else {
            type_into(&mut h, "Stock top over the jaws", "0.005");
        }
        pick(&mut h, "Place");
        assert_eq!(held_pair(&h), (16., 8., true));
        assert_eq!(h.state().state.history.done_len(), before + 1);
        h.state_mut().state.run(CommandKind::Undo);
        h.run_steps(5);
        assert_eq!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).len(), 1);
    }
    let own = Accessory::Parallels { height: 17., thickness: 6., length: 75., spacing: 40. };
    let entry = Entry { name: "Own pair".into(), note: None, shipped: false, what: What::Item(ItemKind::Accessory(own)), fits: None };
    let st = &mut h.state_mut().state;
    let cmd = add::command(st, "Setup1", &entry).expect("library entry");
    st.run(cmd);
    h.run_steps(4);
    assert_eq!(held_pair(&h), (17., 6., true));
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).len(), 1);
}

#[test]
fn own_parallels_other_height_shows_the_new_projection_on_stock_change() {
    let mut h = held_page(53.72, false);
    parallel_list(&mut h);
    pick(&mut h, "Other height…");
    let done = h.state().state.history.done_len();
    type_into(&mut h, "Bar thickness", "6");
    assert_eq!(h.state().state.history.done_len(), done, "waiting for a height");
    type_into(&mut h, "Other height", "17");
    assert_eq!(held_pair(&h), (17., 6., true));
    type_into(&mut h, "Bar thickness", "7");
    assert_eq!(held_pair(&h), (17., 7., true));
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(held_pair(&h), (17., 6., true));
    let st = &mut h.state_mut().state;
    let at = Location { pos: Point3::new(-32.0, -26.86, -7.0), ..Default::default() };
    let stock = SetStock::new(&st.world, StockShape::Box { dx: 64., dy: 53.72, dz: 32. }, at).expect("stock");
    st.execute_edit(stock);
    h.run_steps(4);
    assert_eq!(held_pair(&h), (17., 6., true));
    assert!(h.query_by_label_contains("Stock edits keep this pair").is_some());
    let above = |h: &H| camcraft_app::fixture_library::capture(&h.state().state.world, Some("Setup1")).expect("setup").above_jaws;
    assert_eq!(above(&h), Some(4.));
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(4);
    assert_eq!(above(&h), Some(1.));
}

#[test]
fn own_parallels_an_unusable_matching_pair_never_becomes_a_thinner_one() {
    let mut h = held_page(12., false);
    let before = h.state().state.history.done_len();
    type_into(&mut h, ABOVE, "0");
    let st = &h.state().state;
    assert_eq!(st.history.done_len(), before, "the only listed 16 mm pair is 8 mm thick");
    assert_eq!(camcraft_app::fixture::tagged(&st.world, Some("Setup1")).len(), 1);
    assert!(st.status.contains("do not fit") || st.status.contains("too thick"), "{}", st.status);
}

#[test]
fn own_parallels_card_height_updates_the_vise_and_undo_restores_the_original_fit() {
    for raised in [false, true] {
        let mut h = held_page(53.72, raised);
        if !raised {
            parallel_list(&mut h);
            pick(&mut h, "16 mm 0.000 above the jaws");
        }
        let original = held_pair(&h);
        let before = h.state().state.history.done_len();
        let above = |h: &H| camcraft_app::fixture_library::capture(&h.state().state.world, Some("Setup1")).expect("setup").above_jaws;
        let old_above = above(&h);
        h.get_by_role_and_label(Role::SpinButton, "Height").scroll_to_me();
        h.run_steps(3);
        type_into(&mut h, "Height", "50");
        pick(&mut h, "Apply sizes");
        assert_eq!(held_pair(&h), original);
        assert_eq!(above(&h), old_above);
        assert_eq!(h.state().state.history.done_len(), before);
        h.get_by_role_and_label(Role::SpinButton, "Height").scroll_to_me();
        h.run_steps(3);
        type_into(&mut h, "Height", "19");
        pick(&mut h, "Apply sizes");
        assert_eq!(held_pair(&h), (19., original.1, true));
        assert_eq!(above(&h), Some(3.));
        let row = h.get_by_role_and_label(Role::ComboBox, "Parallels").rect();
        assert!(super::structural::painted(&h).iter().any(|(t, p)| t == "19 mm" && row.contains(*p)));
        assert_eq!(h.state().state.history.done_len(), before + 1);
        h.state_mut().state.run(CommandKind::Undo);
        h.run_steps(4);
        assert_eq!(held_pair(&h), original);
        assert_eq!(above(&h), old_above);
    }
}
