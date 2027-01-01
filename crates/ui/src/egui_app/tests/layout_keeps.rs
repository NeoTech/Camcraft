//! What the user holds stays in the hand when the layout changes under it: a number that is half
//! typed, a text, an open list, a pull that is going on, and the focus of the keys alone. The
//! layout changes by the width of the pane, by higher rows, by a scroll bar, by a line that comes
//! above, by other units and by a longer name.
//! Gate map: covers ui::egui_app::layout::{row_id, kit_row, kit_fill, card_parts, card_facts}.
//! Provenance: our own tests over real key and pointer events; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::operation::{Height, HeightReference, OpType};
use camcraft_app::units::Unit;

use super::pane_fold::H;
use super::*;
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_HEIGHTS};
use crate::setup_groups::HomeGroup;
use crate::state::SetupPage;

type Change = (&'static str, f32, fn(&mut H));

fn wide(h: &mut H, points: f32) {
    h.state_mut().dock.set_width(&Tab::Properties, points);
}

fn shorter(h: &mut H) {
    h.set_size(Vec2::new(1366.0, 620.0));
}

/// Each way in which the rows change: its name, the width of the pane before it, and the change.
const CHANGES: [Change; 11] = [
    ("two lines for a row", 296.0, |h| wide(h, 160.0)),
    ("two columns again", 160.0, |h| wide(h, 296.0)),
    ("a little narrower", 264.0, |h| wide(h, 252.0)),
    ("higher rows", 296.0, |h| h.state_mut().state.session_prefs.library.comfortable_rows = true),
    ("higher rows on two lines", 296.0, |h| {
        wide(h, 160.0);
        h.state_mut().state.session_prefs.library.comfortable_rows = true;
    }),
    ("a scroll bar", 296.0, shorter),
    ("a scroll bar on two lines", 160.0, shorter),
    ("a line above it", 160.0, |h| {
        if let OpParams::Contour { top_z, .. } = &mut h.state_mut().state.op_ui.params {
            *top_z = Height { reference: HeightReference::TopOfSelection, offset: 1.0 };
        }
    }),
    ("a second setup of the same offset", 296.0, |h| {
        for _ in 0..2 {
            h.state_mut().state.run(CommandKind::CreateSetup { name: None, datum_from: None });
        }
        h.state_mut().state.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    }),
    ("a longer name of the tool", 160.0, |h| {
        let st = &mut h.state_mut().state;
        let (_, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("a tool");
        let name = "ROUGHING_TOOL_WITH_A_VERY_LONG_NAME_OF_ITS_OWN";
        st.run(CommandKind::AddTool { name: name.into(), tool });
        st.op_ui.tool = name.into();
    }),
    ("an edit of another field", 160.0, |h| {
        if let OpParams::Contour { clearance_z, .. } = &mut h.state_mut().state.op_ui.params {
            clearance_z.offset = -0.123_456_789_012_345;
        }
    }),
];

/// The contour page with its tool and its heights open.
fn page(points: f32) -> H {
    let mut h = super::contour_page::contour();
    h.set_size(Vec2::new(1366.0, 2600.0));
    wide(&mut h, points);
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(OpType::Contour, SEC_HEIGHTS);
    st.op_groups.set_open(OpType::Contour, SEC_FEEDS, true);
    st.op_tab = SEC_HEIGHTS;
    h.run_steps(5);
    h
}

fn node<'a>(h: &'a H, role: Role, label: &'a str) -> egui_kittest::Node<'a> {
    h.query_all_by_role_and_label(role, label).next().unwrap_or_else(|| panic!("no {role:?} {label}"))
}

fn stepdown(h: &H) -> f64 {
    let OpParams::Contour { stepdown, .. } = h.state().state.op_ui.params else { panic!("a contour") };
    stepdown
}

fn type_over(h: &mut H, label: &str, text: &str) {
    node(h, Role::SpinButton, label).click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    node(h, Role::SpinButton, label).type_text(text);
    h.run_steps(2);
}

#[test]
fn a_half_typed_number_stays_through_each_change() {
    for (what, points, change) in CHANGES {
        let mut h = page(points);
        let before = stepdown(&h);
        type_over(&mut h, "Stepdown", "0.1234567890123");
        change(&mut h);
        h.run_steps(5);
        assert!(node(&h, Role::SpinButton, "Stepdown").is_focused(), "{what}: the field has the keys");
        assert_eq!(stepdown(&h).to_bits(), before.to_bits(), "{what}: nothing is taken before the end of the text");
        node(&h, Role::SpinButton, "Stepdown").type_text("4");
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert_eq!(stepdown(&h), 0.123_456_789_012_34, "{what}: each digit of before and the one after");
    }
}

/// The focus alone, on each kind of control, and through other units too.
#[test]
fn the_focus_stays_on_its_control_through_each_change() {
    let units: Change = ("other units", 160.0, |h| h.state_mut().state.run(CommandKind::SetUnits(Unit::Inches)));
    let controls = [
        (Role::SpinButton, "Stepdown"),
        (Role::SpinButton, "Feed"),
        (Role::ComboBox, "From"),
        (Role::ComboBox, "Coolant"),
        (Role::CheckBox, "Use Tilted plane (3+2)"),
        (Role::CheckBox, "Override finish feed"),
        (Role::Button, "Choose from library\u{2026}"),
    ];
    let mut lost = Vec::new();
    for (what, points, change) in CHANGES.into_iter().chain([units]) {
        let mut h = page(points);
        for (role, label) in controls {
            node(&h, role, label).focus();
            h.run_steps(2);
            assert!(node(&h, role, label).is_focused(), "{label} takes the focus at {points}");
            let mut h = {
                let mut h = page(points);
                node(&h, role, label).focus();
                h.run_steps(2);
                h
            };
            change(&mut h);
            h.run_steps(5);
            // A feed gives the keys back when its unit changes, on each layout (#10466).
            let feed = what == units.0 && label == "Feed";
            if !feed && !node(&h, role, label).is_focused() {
                lost.push(format!("{what}: {role:?} {label}"));
            }
        }
        h.run_steps(1);
    }
    assert!(lost.is_empty(), "the focus is lost:\n{}", lost.join("\n"));
}

#[test]
fn an_open_list_stays_open_through_each_change() {
    for (what, points, change) in CHANGES {
        let mut h = page(points);
        // The list stands in the part of the page that a short window still shows.
        h.state_mut().state.op_groups.set_open(OpType::Contour, SEC_FEEDS, false);
        h.run_steps(4);
        let row = |h: &H| h.query_all_by_label("Bottom of stock").count();
        assert_eq!(row(&h), 0, "{what}: the list is closed");
        node(&h, Role::ComboBox, "From").click();
        h.run_steps(3);
        assert_eq!(row(&h), 1, "{what}: the list is open");
        change(&mut h);
        h.run_steps(5);
        assert_eq!(row(&h), 1, "{what}: the list is still open");
    }
}

#[test]
fn a_pull_goes_on_through_each_change() {
    for (what, points, change) in CHANGES {
        let mut h = page(points);
        let before = stepdown(&h);
        let at = node(&h, Role::SpinButton, "Stepdown").rect().left_center() + Vec2::new(20.0, 0.0);
        let moved = |h: &mut H, up: f32| {
            h.event(egui::Event::PointerMoved(at - Vec2::new(0.0, up)));
            h.run_steps(1);
        };
        moved(&mut h, 0.0);
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
        (1..=4).for_each(|i| moved(&mut h, 4.0 * i as f32));
        let half = stepdown(&h);
        assert!(half > before, "{what}: the pull changes the number");
        change(&mut h);
        h.run_steps(4);
        (5..=8).for_each(|i| moved(&mut h, 4.0 * i as f32));
        assert!(stepdown(&h) > half, "{what}: the same pull goes on: {before}, {half}, {}", stepdown(&h));
    }
}

/// A text field of the setup page, and a number beside it.
#[test]
fn a_half_typed_text_stays_through_the_widths() {
    for (from, to) in [(296.0, 160.0), (160.0, 296.0)] {
        let mut h = Harness::builder().with_size(Vec2::new(1366.0, 4200.0)).build_ui_state(frame, super::setup_page_fit::job());
        h.run_steps(3);
        wide(&mut h, from);
        crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
        let folds = &mut h.state_mut().state.setup_groups;
        folds.all_more = true;
        HomeGroup::ALL.iter().for_each(|g| folds.set_open(*g, *g == HomeGroup::Stock));
        h.run_steps(5);
        node(&h, Role::TextInput, "Points").click();
        h.run_steps(2);
        node(&h, Role::TextInput, "Points").type_text("10,2");
        h.run_steps(2);
        wide(&mut h, to);
        h.run_steps(5);
        assert!(node(&h, Role::TextInput, "Points").is_focused(), "{from} to {to}: the field has the keys");
        node(&h, Role::TextInput, "Points").type_text("0");
        h.run_steps(2);
        assert_eq!(node(&h, Role::TextInput, "Points").value().as_deref(), Some("10,20"), "{from} to {to}");
    }
}

/// Two rows with one name on a page are two fields: what is typed in one is not in the other.
#[test]
fn rows_of_one_name_do_not_share_what_they_hold() {
    for points in [296.0, 160.0] {
        let mut h = page(points);
        let fields = |h: &H| h.query_all_by_role_and_label(Role::SpinButton, "Offset").map(|n| (format!("{:?}", n.accesskit_node().id()), n.is_focused(), n.value())).collect::<Vec<_>>();
        let n = fields(&h).len();
        assert!(n >= 3, "{points}: each height has its row");
        let ids: std::collections::BTreeSet<String> = fields(&h).into_iter().map(|f| f.0).collect();
        assert_eq!(ids.len(), n, "{points}: each has its own identity");
        let before = fields(&h);
        h.query_all_by_role_and_label(Role::SpinButton, "Offset").nth(1).expect("the second").click();
        h.run_steps(2);
        h.query_all_by_role_and_label(Role::SpinButton, "Offset").nth(1).expect("the second").type_text("7");
        h.run_steps(2);
        let now = fields(&h);
        assert_eq!(now.iter().filter(|f| f.1).count(), 1, "{points}: one has the keys");
        for i in (0..n).filter(|i| *i != 1) {
            assert_eq!(now[i].2, before[i].2, "{points}: the field {i} shows its own number");
        }
    }
}

/// Two parts of one page have a row of the same name ("Type" of the entry and of the lead out),
/// and two vises have the same rows. The first goes away while the second holds a typed number, and
/// the other way round: what was typed is never in the other field.
#[test]
fn a_row_that_goes_never_gives_its_text_to_its_neighbour() {
    use crate::egui_app::{fields, layout};
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Two {
        first: f64,
        second: f64,
        on: [bool; 2],
    }
    for typed_in in [0, 1] {
        for gone in [0, 1] {
            let start = Two { first: 1.0, second: 2.0, on: [true; 2] };
            let mut h = Harness::builder().with_size(Vec2::new(400.0, 300.0)).build_ui_state(
                |ui, v: &mut Two| {
                    layout::card(ui, |ui| {
                        for (i, part) in ["Entry", "Lead out"].into_iter().enumerate() {
                            if v.on[i] {
                                let x = if i == 0 { &mut v.first } else { &mut v.second };
                                layout::group(ui, part, None, |ui| layout::prop_row(ui, "Length", |ui| fields::num(ui, Unit::Millimeters, x)));
                            }
                        }
                    });
                },
                start,
            );
            h.run_steps(3);
            h.query_all_by_role_and_label(Role::SpinButton, "Length").nth(typed_in).expect("the field").click();
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
            h.run_steps(2);
            h.query_all_by_role_and_label(Role::SpinButton, "Length").nth(typed_in).expect("the field").type_text("77");
            h.run_steps(2);
            h.state_mut().on[gone] = false;
            h.run_steps(3);
            h.key_press(Key::Enter);
            h.run_steps(4);
            let now = *h.state();
            let of = |v: Two, i: usize| if i == 0 { v.first } else { v.second };
            assert_eq!(of(now, 1 - typed_in), of(start, 1 - typed_in), "typed in {typed_in}, {gone} goes: the other number is as it was");
            let want = if gone == typed_in { of(start, typed_in) } else { 77.0 };
            assert_eq!(of(now, typed_in), want, "typed in {typed_in}, {gone} goes");
        }
    }
}

/// The document steps back and on while a number is typed: the vise above it comes again, and
/// goes. The number is never on the other vise.
#[test]
fn an_undo_never_gives_a_typed_number_to_the_row_of_another_vise() {
    const JAWS: &str = "Jaw opening";
    for (what, first_stands, step) in [("undo", false, CommandKind::Undo), ("redo", true, CommandKind::Redo)] {
        let mut h = super::contour_page::contour();
        h.set_size(Vec2::new(1366.0, 2600.0));
        let st = &mut h.state_mut().state;
        st.run(CommandKind::CreateSetup { name: Some("Setup1".into()), datum_from: None });
        st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
        for i in 0..2 {
            let params = camcraft_app::vise::size("6 in").map(camcraft_app::vise::ViseSize::half_open).expect("6 in");
            let pos = [0.0, 0.0, 300.0 + 400.0 * f64::from(i)];
            st.run(CommandKind::InsertBuiltinVise { setup: Some("Setup1".into()), params, fit_stock: false, pos, yaw_deg: 0.0 });
        }
        let names = camcraft_app::fixture::list(&st.world, Some("Setup1"));
        assert_eq!(names.len(), 2);
        st.run(CommandKind::DeleteFixture(names[0].clone()));
        if first_stands {
            st.run(CommandKind::Undo);
        }
        st.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures);
        h.run_steps(5);
        let fields = |h: &H| h.query_all_by_role_and_label(Role::SpinButton, JAWS).map(|n| n.accesskit_node().value().unwrap_or_default()).collect::<Vec<_>>();
        let was = fields(&h);
        assert_eq!(was.len(), 1 + usize::from(first_stands), "{what}");
        h.query_all_by_role_and_label(Role::SpinButton, JAWS).last().expect("the second vise").click();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        h.run_steps(2);
        h.query_all_by_role_and_label(Role::SpinButton, JAWS).last().expect("the second vise").type_text("43.5");
        h.run_steps(2);
        assert!(fields(&h).last().is_some_and(|v| v.contains("43.5")), "{what}: {:?}", fields(&h));
        h.state_mut().state.run(step);
        h.run_steps(4);
        let now = fields(&h);
        assert_eq!(now.len(), 2 - usize::from(first_stands), "{what}: the vise above comes or goes");
        h.key_press(Key::Enter);
        h.run_steps(4);
        if !first_stands {
            let other = &fields(&h)[0];
            assert!(!other.contains("43.5"), "{what}: the vise that came has {other}");
        }
        let st = &h.state().state;
        let first = camcraft_app::fixture::list(&st.world, Some("Setup1")).contains(&names[0]);
        assert_eq!(first, !first_stands, "{what}: the step of the document stands");
    }
}
