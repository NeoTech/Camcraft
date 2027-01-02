//! #9717: a number that was typed on the Stock page of one setup is not on the
//! page of the next setup, and the next "Around the model" does not use it.
//! A setup that opens again, or that takes the stock over, has its own room.
//! Gate map: covers ui::state::state_stock_pose, ui::egui_app::stock_page,
//! ui::egui_app::stock_quick_op, app::stock_fit.
//! Provenance: our own page law over the real shell.

use super::*;
use crate::egui_app::tests::untouched_fields::type_digits;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::stock::StockShape;
use camcraft_app::{model, setup};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

const TYPED: &str = "43.5";

fn send(h: &mut H, kind: CommandKind) {
    h.state_mut().state.pending.push_back(kind);
    h.run_steps(4);
}

fn activate(h: &mut H, name: &str) {
    send(h, CommandKind::ActivateSetup(Some(name.into())));
    assert_eq!(setup::active(&h.state().state.world).as_deref(), Some(name));
}

/// A 40 x 40 x 20 part and two setups on the Stock page: Setup1 is active and
/// has the proposed block, Setup2 has no stock.
fn two_setups() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1600.0)).build_ui_state(frame, ShellUi::fresh());
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    let mesh = cube(Point3::ZERO, Point3::new(40.0, 40.0, 20.0));
    h.state_mut().state.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", mesh));
    h.run_steps(4);
    send(&mut h, CommandKind::AddSetup { carry: false });
    activate(&mut h, "Setup1");
    assert!(stock(&h, "Setup1").is_some() && stock(&h, "Setup2").is_none());
    h
}

fn stock(h: &H, name: &str) -> Option<StockShape> {
    let w = &h.state().state.world;
    model::stock_def_of(w, &setup::stock_entity(w, Some(name))?)
}

/// The number that the field `label` shows.
#[track_caller]
fn shown(h: &H, label: &str) -> f64 {
    let text = h.get_by_role_and_label(Role::SpinButton, label).accesskit_node().value().unwrap_or_default().to_owned();
    let number = text.split_whitespace().next().and_then(|t| t.parse().ok());
    number.unwrap_or_else(|| panic!("{label} shows a number: {text:?}"))
}

/// The "Depth" field of "Quick op": a page that keeps that form behind the
/// "Advanced" line of the Stock group shows it after a click on the line.
fn open_quick_op(h: &mut H) {
    if h.query_by_role_and_label(Role::SpinButton, "Depth").is_none() {
        h.get_by_label("Advanced: Stock").scroll_to_me();
        h.run_steps(3);
        h.get_by_label("Advanced: Stock").click();
        h.run_steps(3);
    }
}

fn round(h: &H, name: &str) -> [f64; 2] {
    let Some(StockShape::Cylinder { diameter, height }) = stock(h, name) else { panic!("{name} has a cylinder") };
    [diameter, height].map(|v| (v * 100.0).round() / 100.0)
}

/// The size of a box: a fit in a turned frame is right to a rounding only.
fn block(h: &H, name: &str) -> [f64; 3] {
    let Some(StockShape::Box { dx, dy, dz }) = stock(h, name) else { panic!("{name} has a box") };
    [dx, dy, dz].map(|v| (v * 1e6).round() / 1e6)
}

/// Look at Setup2, change nothing, and come back to Setup1.
fn look_at_setup_2(h: &mut H) {
    activate(h, "Setup2");
    activate(h, "Setup1");
}

#[test]
fn a_typed_add_sides_stays_in_its_setup() {
    let mut h = two_setups();
    type_digits(&mut h, "Add sides", 0, TYPED);
    assert_eq!(stock(&h, "Setup1"), Some(StockShape::Box { dx: 127.0, dy: 127.0, dz: 24.0 }));
    activate(&mut h, "Setup2");
    assert_eq!(shown(&h, "Add sides"), 2.0, "nobody typed a number for setup 2");
    activate(&mut h, "Setup1");
    assert_eq!(shown(&h, "Add sides"), 43.5, "setup 1 reads its own stock");
}

/// The block of Setup2 cuts into the part, so it has no room of its own.
#[test]
fn around_the_model_in_setup_2_uses_no_room_of_setup_1() {
    let mut h = two_setups();
    activate(&mut h, "Setup2");
    let small = StockShape::Box { dx: 10.0, dy: 10.0, dz: 10.0 };
    send(&mut h, CommandKind::SetStock { shape: small.clone(), pos: [0.0; 3], yaw_deg: 0.0 });
    activate(&mut h, "Setup1");
    type_digits(&mut h, "Add sides", 0, TYPED);
    activate(&mut h, "Setup2");
    assert_eq!(stock(&h, "Setup2"), Some(small), "the switch changes no stock");
    h.pick_choice("Size", "Around the model");
    assert_eq!(stock(&h, "Setup2"), Some(StockShape::Box { dx: 44.0, dy: 44.0, dz: 24.0 }), "2 mm on each side");
}

#[test]
fn a_typed_add_all_round_stays_in_its_setup() {
    let mut h = two_setups();
    h.pick_choice("Stock shape", "Cylinder");
    type_digits(&mut h, "Add all round", 0, TYPED);
    let Some(StockShape::Cylinder { height, .. }) = stock(&h, "Setup1") else { panic!("setup 1 has a cylinder") };
    assert_eq!(height, 107.0, "43.5 mm above and below the part");
    activate(&mut h, "Setup2");
    h.pick_choice("Stock shape", "Cylinder");
    let Some(StockShape::Cylinder { height, .. }) = stock(&h, "Setup2") else { panic!("setup 2 has a cylinder") };
    assert_eq!(height, 24.0, "2 mm above and below the part");
}

#[test]
fn a_typed_quick_op_depth_stays_in_its_setup() {
    let mut h = two_setups();
    open_quick_op(&mut h);
    type_digits(&mut h, "Depth", 0, TYPED);
    assert_eq!(shown(&h, "Depth"), 43.5);
    activate(&mut h, "Setup2");
    open_quick_op(&mut h);
    assert_eq!(shown(&h, "Depth"), 1.0, "nobody typed a depth for setup 2");
    activate(&mut h, "Setup1");
    open_quick_op(&mut h);
    assert_eq!(shown(&h, "Depth"), 43.5, "the draft of setup 1 is kept");
}

#[test]
fn a_cylinder_keeps_its_typed_room_when_its_setup_opens_again() {
    let mut h = two_setups();
    h.pick_choice("Stock shape", "Cylinder");
    type_digits(&mut h, "Add all round", 0, TYPED);
    assert_eq!(round(&h, "Setup1"), [143.57, 107.0]);
    look_at_setup_2(&mut h);
    h.pick_choice("Size", "Around the model");
    assert_eq!(shown(&h, "Add all round"), 43.5);
    assert_eq!(round(&h, "Setup1"), [143.57, 107.0], "the room that the user typed");
}

#[test]
fn a_carried_cylinder_keeps_its_room_in_the_new_setup() {
    let mut h = two_setups();
    h.pick_choice("Stock shape", "Cylinder");
    type_digits(&mut h, "Add all round", 0, TYPED);
    send(&mut h, CommandKind::AddSetup { carry: true });
    activate(&mut h, "Setup3");
    assert_eq!(round(&h, "Setup3"), [143.57, 107.0], "the stock came with the setup");
    h.pick_choice("Size", "Around the model");
    assert_eq!(round(&h, "Setup3"), [143.57, 107.0], "the room of the stock that came");
}

#[test]
fn a_turned_box_keeps_its_room_when_its_setup_opens_again() {
    let mut h = two_setups();
    let shape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 24.0 };
    let pos = [20.0, 20.0, -2.0];
    send(&mut h, CommandKind::SetStock { shape, pos, yaw_deg: 90.0 });
    look_at_setup_2(&mut h);
    h.pick_choice("Size", "Around the model");
    assert_eq!(shown(&h, "Add sides"), 10.0);
    assert_eq!(block(&h, "Setup1"), [60.0, 60.0, 24.0], "10 mm on each side, 2 mm above and below");
}

/// The four sides are those of the box's own axes: X of the box is Y of the
/// setup, and the page shows a field for each.
#[test]
fn a_turned_box_with_different_sides_keeps_them() {
    let mut h = two_setups();
    let shape = StockShape::Box { dx: 50.0, dy: 60.0, dz: 24.0 };
    send(&mut h, CommandKind::SetStock { shape, pos: [20.0, 21.0, -2.0], yaw_deg: 90.0 });
    look_at_setup_2(&mut h);
    assert_eq!(h.state().state.stock_ui.fit_sides, [4.0, 6.0, 10.0, 10.0, 2.0, 2.0]);
    h.pick_choice("Size", "Around the model");
    assert_eq!(block(&h, "Setup1"), [50.0, 60.0, 24.0], "no side was folded into another one");
}

/// A cylinder that lies along X is measured on its own axis.
#[test]
fn a_laid_cylinder_keeps_its_typed_room_when_its_setup_opens_again() {
    let mut h = two_setups();
    h.pick_choice("Stock shape", "Cylinder");
    type_digits(&mut h, "Add all round", 0, TYPED);
    let rot = camcraft_app::geometry::stock_axis::stock_axis_rot(camcraft_app::geometry::stock_axis::StockAxis::X, [0.0; 3]).expect("a turn");
    let kind = camcraft_app::stock_fit::FitKind::Cylinder(43.5);
    let (shape, at) = camcraft_app::stock_fit::fitted_turned(&h.state().state.world, Some("Setup1"), kind, rot).expect("fits");
    send(&mut h, CommandKind::SetStockPose { shape, pos: [at.x, at.y, at.z], rot });
    let laid = round(&h, "Setup1");
    look_at_setup_2(&mut h);
    h.pick_choice("Size", "Around the model");
    assert_eq!(round(&h, "Setup1"), laid, "43.5 mm about the part on the axis of the cylinder");
}

/// A fixed size that cuts into the part has no room to read: the number that
/// the user typed in this setup is still there.
#[test]
fn a_typed_room_is_kept_beside_a_stock_that_has_none() {
    let mut h = two_setups();
    type_digits(&mut h, "Add sides", 0, TYPED);
    send(&mut h, CommandKind::SetStock { shape: StockShape::Box { dx: 10.0, dy: 10.0, dz: 10.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    look_at_setup_2(&mut h);
    h.pick_choice("Size", "Around the model");
    assert_eq!(stock(&h, "Setup1"), Some(StockShape::Box { dx: 127.0, dy: 127.0, dz: 24.0 }));
}

/// A control: the room that is kept for a setup goes with the setup.
#[test]
fn a_new_setup_with_the_name_of_a_deleted_one_has_the_start_room() {
    let mut h = two_setups();
    activate(&mut h, "Setup2");
    type_digits(&mut h, "Add sides", 0, TYPED);
    activate(&mut h, "Setup1");
    send(&mut h, CommandKind::DeleteSetup("Setup2".into()));
    send(&mut h, CommandKind::AddSetup { carry: false });
    activate(&mut h, "Setup2");
    assert_eq!(shown(&h, "Add sides"), 2.0);
}

/// The window keeps the forms of all its documents: "Setup1" of a new document
/// is another setup than "Setup1" of the one before.
#[test]
fn a_typed_quick_op_depth_stays_in_its_document() {
    let mut h = two_setups();
    open_quick_op(&mut h);
    type_digits(&mut h, "Depth", 0, TYPED);
    let first = h.state().state.document_id();
    send(&mut h, CommandKind::NewDocument);
    assert_ne!(h.state().state.document_id(), first, "a second document");
    assert_eq!(setup::active(&h.state().state.world).as_deref(), Some("Setup1"));
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    open_quick_op(&mut h);
    assert_eq!(shown(&h, "Depth"), 1.0, "nobody typed a depth in the new document");
    send(&mut h, CommandKind::ActivateDocument(first));
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    open_quick_op(&mut h);
    assert_eq!(shown(&h, "Depth"), 43.5, "the first document has its own");
}

/// A document that opens in the untouched blank tab takes over the drafts of
/// that tab, and its first stock has the same name.
#[test]
fn a_room_stays_in_its_document() {
    let mut st = ShellUi::fresh().state;
    st.sync_setup_ui();
    let (tab, document) = (st.document_id(), st.history.identity());
    st.stock_ui.fit_sides = [9.0; 6];
    st.stock_ui.fit_margin = 9.0;
    st.run(CommandKind::NewDocument);
    assert!(st.document_id() == tab && st.history.identity() != document, "another document in the same tab");
    st.sync_setup_ui();
    assert_eq!((st.stock_ui.fit_sides, st.stock_ui.fit_margin), ([2.0; 6], 2.0));
}

/// A control, the same before and after #9717: one setup that goes from four
/// different sides to a cylinder folds them to the one that the page shows.
#[test]
fn four_sides_fold_when_the_same_setup_loses_its_box() {
    let mut h = two_setups();
    send(&mut h, CommandKind::StockFitSides { sides: [1.0, 3.0, 0.0, 2.0, 0.5, 4.0] });
    h.get_by_label("Each side on its own").click();
    h.run_steps(3);
    h.pick_choice("Stock shape", "Cylinder");
    assert_eq!(h.state().state.stock_ui.fit_sides, [1.0, 1.0, 1.0, 1.0, 0.5, 4.0]);
    h.pick_choice("Stock shape", "Box");
    assert_eq!(stock(&h, "Setup1"), Some(StockShape::Box { dx: 42.0, dy: 42.0, dz: 24.5 }));
}
