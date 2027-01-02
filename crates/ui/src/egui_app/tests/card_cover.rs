//! Nothing in a card stands over a number or a refusal: a button inside a field takes each
//! press that starts on it, a refused text says so whole under its field, and a word beside a
//! number never lies over its digits, its sign or its unit.
//! Gate map: covers ui::egui_app::layout::auto_row, card_facts, kit_row and fields::numeric.
//! Provenance: our own tests over real pointer and key events; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::operation::{AutoField, Height, OpType, SeedInputs, auto_seed};
use camcraft_app::units::Unit;

use super::card_walk::texts;
use super::pane_fold::H;
use super::*;
use crate::egui_app::fields;
use crate::egui_app::layout;
use crate::egui_app::op_tabs::SEC_HEIGHTS;
use crate::setup_groups::HomeGroup;
use crate::state::SetupPage;

/// Press at `from`, pull by `by` and let go, with real events.
fn pull<S>(h: &mut Harness<'static, S>, from: egui::Pos2, by: Vec2) {
    let press = |h: &mut Harness<'static, S>, pos, pressed| {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    };
    h.event(egui::Event::PointerMoved(from));
    h.run_steps(2);
    press(h, from, true);
    for i in 1..=5 {
        h.event(egui::Event::PointerMoved(from + by * (i as f32 / 5.0)));
        h.run_steps(1);
    }
    press(h, from + by, false);
    h.run_steps(3);
}

/// Both kinds of automatic row: a value that may be stated, and a number whose 0 is automatic.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Two {
    opt: Option<f64>,
    num: f64,
}

fn two(width: f32) -> Harness<'static, Two> {
    let mut h = Harness::builder().with_size(Vec2::new(500.0, 200.0)).build_ui_state(
        move |ui, v: &mut Two| {
            ui.set_max_width(width);
            layout::card(ui, |ui| {
                let seed = auto_seed(OpType::Drill, AutoField::BreakThrough, SeedInputs::new());
                layout::auto_opt(ui, "Break-through", "Default", &mut v.opt, "1 mm", seed, |ui, x| fields::num(ui, Unit::Millimeters, x));
                layout::auto_value(ui, "Peck depth", "Auto", &mut v.num, "by the cycle", 2.0, |ui, x| fields::num(ui, Unit::Millimeters, x));
            });
        },
        Two { opt: Some(0.3), num: 2.5 },
    );
    h.run_steps(3);
    h
}

#[test]
fn a_press_on_the_way_back_to_automatic_never_changes_the_number() {
    for width in [148.0, 214.0, 284.0] {
        for toggle in ["Default", "Auto"] {
            for by in [Vec2::new(0.0, -20.0), Vec2::new(0.0, 20.0), Vec2::new(-20.0, 0.0), Vec2::new(20.0, 0.0), Vec2::new(0.0, -4.0)] {
                let mut h = two(width);
                let before = *h.state();
                let at = h.get_by_role_and_label(Role::CheckBox, toggle).rect().center();
                pull(&mut h, at, by);
                let now = *h.state();
                // A press that ends on the button may be its click, and that is the automatic value.
                let automatic = Two { opt: if toggle == "Default" { None } else { before.opt }, num: if toggle == "Auto" { 0.0 } else { before.num } };
                assert!(now == before || now == automatic, "{width}, {toggle}, pulled by {by:?}: {before:?} became {now:?}");
            }
            let mut h = two(width);
            let at = h.get_by_role_and_label(Role::CheckBox, toggle).rect().center();
            h.event(egui::Event::PointerMoved(at));
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                h.run_steps(1);
            }
            h.run_steps(2);
            let gone = if toggle == "Default" { h.state().opt.is_none() } else { h.state().num == 0.0 };
            assert!(gone, "{width}: a click on {toggle} still gives the automatic value");
        }
        // The number beside it is still pulled.
        let mut h = two(width);
        let at = h.get_by_role_and_label(Role::SpinButton, "Break-through").rect().left_center() + Vec2::new(14.0, 0.0);
        pull(&mut h, at, Vec2::new(0.0, -20.0));
        assert!(h.state().opt.is_some_and(|v| v > 0.3), "{width}: {:?}", h.state());
    }
}

/// A long text stands in the field: the way back is under it, and its click counts also when the
/// press ends the typing and the button goes back into the field.
#[test]
fn a_click_on_the_way_back_counts_while_a_long_text_ends() {
    for text in ["0.1234567890123", "000000000000007", "7", "-"] {
        let mut h = two(148.0);
        h.get_by_role_and_label(Role::SpinButton, "Break-through").click();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(2);
        h.get_by_role_and_label(Role::SpinButton, "Break-through").type_text(text);
        h.run_steps(2);
        let (field, back) = (h.get_by_role_and_label(Role::SpinButton, "Break-through").rect(), h.get_by_role_and_label(Role::CheckBox, "Default").rect());
        assert_eq!(back.top() >= field.bottom() - 1.0, text.len() > 10, "{text}: {back:?} and {field:?}");
        let at = back.center();
        h.event(egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(if pressed { 2 } else { 1 });
        }
        h.run_steps(2);
        assert_eq!(h.state().opt, None, "{text}: automatic again");
    }
}

const PANES: [f32; 3] = [160.0, 226.0, 296.0];

fn pane_of(h: &H) -> egui::Rect {
    h.get_by_role_and_label(Role::Pane, "Properties").rect()
}

/// Each line of `words` is drawn, and nothing of it is outside its clip or the pane.
fn whole(h: &H, words: &str, what: &str) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect().expand(2.5);
    let all = texts(h);
    let t = all.iter().find(|t| t.words.contains(words)).unwrap_or_else(|| panic!("{what}: {words:?} is not drawn"));
    assert!(t.shown().contains_rect(t.at.shrink(1.0)) && pane.contains_rect(t.at), "{what}: {words:?} at {:?} shows only {:?}", t.at, t.shown());
}

const NO_NUMBER: &str = "Enter a finite number; previous value kept.";

fn field<'a>(h: &'a H, label: &'a str) -> egui_kittest::Node<'a> {
    h.query_all_by_label(label)
        .find(|n| matches!(n.accesskit_node().role(), Role::SpinButton | Role::TextInput))
        .unwrap_or_else(|| panic!("no field {label}"))
}

fn type_text(h: &mut H, label: &str, text: &str) {
    field(h, label).click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    field(h, label).type_text(text);
    h.run_steps(2);
}

fn setup_page(pane: f32, group: HomeGroup, lathe: bool) -> H {
    let mut sh = if lathe { ShellUi::fresh() } else { super::setup_page_fit::job() };
    if lathe {
        sh.state.run(CommandKind::LoadBuiltinMachine("Lathe".into()));
    }
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 4200.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    h.state_mut().dock.set_width(&Tab::Properties, pane);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    let folds = &mut h.state_mut().state.setup_groups;
    folds.all_more = true;
    HomeGroup::ALL.iter().for_each(|g| folds.set_open(*g, *g == group));
    h.run_steps(5);
    h
}

#[test]
fn a_refused_number_says_so_whole_under_its_field() {
    use crate::egui_app::setup_sheet_job_row::ALLOWANCE_LABEL;
    use crate::egui_app::setup_workholding_row::ROW_LABEL;
    for pane in PANES {
        let mut h = setup_page(pane, HomeGroup::Stock, false);
        super::setup_settings_page::state_allowance(&mut h, "0.3");
        for (label, lathe) in [(ALLOWANCE_LABEL, false), ("Length (X)", false), (ROW_LABEL, true)] {
            let mut h = if lathe { setup_page(pane, HomeGroup::Workholding, true) } else { setup_page(pane, HomeGroup::Stock, false) };
            if label == ALLOWANCE_LABEL {
                super::setup_settings_page::state_allowance(&mut h, "0.3");
            }
            type_text(&mut h, label, "-");
            h.key_press(Key::Tab);
            h.run_steps(4);
            whole(&h, NO_NUMBER, &format!("{label} at {pane}"));
            let (field, line) = (field(&h, label).rect(), texts(&h).into_iter().find(|t| t.words == NO_NUMBER).expect("the line").at);
            assert!(line.top() >= field.bottom() - 1.0 && line.top() < field.bottom() + 24.0, "{label} at {pane}: the line {line:?} is under {field:?}");
        }
        // The empty allowance has words of its own.
        let mut h = setup_page(pane, HomeGroup::Stock, false);
        super::setup_settings_page::state_allowance(&mut h, "9");
        whole(&h, "Enter a number from 0 to 5 mm", &format!("the empty allowance at {pane}"));
    }
}

/// The heights of a contour in a pane of `pane` points, with the bottom at the fixed `bottom`.
fn heights(pane: f32, unit: Unit, bottom: f64) -> H {
    let mut h = super::contour_page::contour();
    h.set_size(Vec2::new(1366.0, 1800.0));
    h.state_mut().dock.set_width(&Tab::Properties, pane);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::SetUnits(unit));
    st.op_groups.show_only(st.op_ui.params.kind(), SEC_HEIGHTS);
    st.op_tab = SEC_HEIGHTS;
    if let OpParams::Contour { bottom_z, .. } = &mut st.op_ui.params {
        *bottom_z = Height::fixed(bottom);
    }
    h.run_steps(5);
    h
}

#[test]
fn the_z_of_a_height_never_lies_over_its_number() {
    let (mut inside, mut under) = (0, 0);
    for bottom in [-0.123_456_789_012_345, -5.0, -1_234.567_891_234, 1e-12] {
        for unit in [Unit::Millimeters, Unit::Inches] {
            let mut h = heights(160.0, unit, bottom);
            for pane in (160..=420).step_by(6) {
                h.state_mut().dock.set_width(&Tab::Properties, pane as f32);
                h.run_steps(3);
                let fields: Vec<egui::Rect> = ["Offset", "Value"].iter().flat_map(|l| h.query_all_by_role_and_label(Role::SpinButton, l).map(|n| n.rect())).collect();
                assert_eq!((fields.len(), h.query_all_by_role_and_label(Role::SpinButton, "Value").count()), (4, 1), "{pane}: each height");
                let all = texts(&h);
                if bottom > -1.0 && bottom < 0.0 && unit == Unit::Millimeters {
                    assert!(all.iter().any(|t| t.words.starts_with("-0.123456789012345")), "{pane}: each digit is there");
                }
                for at in fields {
                    let mine: Vec<_> = all.iter().filter(|t| at.contains(t.at.center())).collect();
                    let echo = mine.iter().any(|t| t.words.contains('Z'));
                    inside += usize::from(echo);
                    under += usize::from(!echo);
                    for (i, a) in mine.iter().enumerate() {
                        for b in &mine[i + 1..] {
                            assert!(!a.at.intersects(b.at), "{bottom} at {pane}, {unit:?}: {:?} at {:?} and {:?} at {:?}", a.words, a.at, b.words, b.at);
                        }
                        // A number that is wider than the field stands whole under it.
                        let whole = || all.iter().any(|t| t.words.contains("-0.123456789012345 mm") && t.at.top() >= at.bottom() - 1.0 && t.shown().contains_rect(t.at.shrink(1.0)));
                        assert!(a.shown().contains_rect(a.at.shrink(1.5)) || whole(), "{bottom} at {pane}, {unit:?}: {:?} is cut", a.words);
                    }
                }
            }
        }
    }
    assert!(inside > 20 && under > 4, "the walk has both forms: {inside} inside and {under} under");
}

fn button_down(h: &mut H, pos: egui::Pos2, pressed: bool) {
    h.event(egui::Event::PointerMoved(pos));
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
}

/// A refusal is there as soon as it is true: also while a mouse button is down, and after a
/// touch that was cancelled and never had a release.
#[test]
fn a_refusal_never_waits_for_a_release() {
    // The press on another header ends the typing: the refusal is drawn before the group folds.
    let mut h = heights(296.0, Unit::Millimeters, 0.0);
    type_text(&mut h, "Stepdown", "-");
    let header = texts(&h).into_iter().find(|t| t.words == "Passes").expect("a header").at.center();
    button_down(&mut h, header, true);
    whole(&h, NO_NUMBER, "while the button is down");
    button_down(&mut h, header, false);
    // A touch that is cancelled.
    let mut h = setup_page(296.0, HomeGroup::Stock, false);
    let empty = pane_of(&h).right_bottom() - Vec2::new(30.0, 60.0);
    button_down(&mut h, empty, true);
    h.event(egui::Event::PointerGone);
    h.run_steps(2);
    let label = crate::egui_app::setup_sheet_job_row::ALLOWANCE_LABEL;
    field(&h, label).focus();
    h.run_steps(2);
    field(&h, label).type_text("9");
    h.run_steps(2);
    h.key_press(Key::Tab);
    h.run_steps(4);
    whole(&h, "Enter a number from 0 to 5 mm", "after a cancelled touch");
}

/// A pull gives a new number: the refusal and the number of before are gone at once.
#[test]
fn a_pull_shows_no_line_of_before() {
    let mut h = heights(160.0, Unit::Millimeters, -0.123_456_789_012_345);
    type_text(&mut h, "Value", "-");
    h.key_press(Key::Tab);
    h.run_steps(4);
    whole(&h, NO_NUMBER, "the bottom");
    let from = field(&h, "Value").rect().left_center() + Vec2::new(20.0, 0.0);
    button_down(&mut h, from, true);
    for i in 1..=5 {
        h.event(egui::Event::PointerMoved(from - Vec2::new(0.0, 4.0 * i as f32)));
        h.run_steps(1);
    }
    h.run_steps(1);
    let all: Vec<String> = texts(&h).into_iter().map(|t| t.words).collect();
    assert!(!all.iter().any(|t| t == NO_NUMBER || t.contains("-0.123456789012345")), "{all:?}");
}

/// A refused text leaves the number that stays, whole, above the refusal.
#[test]
fn a_refusal_does_not_take_the_place_of_the_whole_number() {
    let mut h = heights(160.0, Unit::Millimeters, -0.123_456_789_012_345);
    type_text(&mut h, "Value", "-");
    h.key_press(Key::Tab);
    h.run_steps(4);
    whole(&h, NO_NUMBER, "the bottom");
    whole(&h, "-0.123456789012345 mm", "the bottom");
    let all = texts(&h);
    let top = |w: &str| all.iter().find(|t| t.words.contains(w)).expect("a line").at.top();
    assert!(top("-0.123456789012345 mm") < top(NO_NUMBER), "the number first");
}

#[test]
fn the_unit_of_a_long_allowance_stays_clear_of_its_digits() {
    for pane in PANES {
        let mut h = setup_page(pane, HomeGroup::Stock, false);
        let label = crate::egui_app::setup_sheet_job_row::ALLOWANCE_LABEL;
        type_text(&mut h, label, "0.0000000000000000123456789012345678901234567890");
        h.key_press(Key::End);
        h.run_steps(3);
        let at = field(&h, label).rect().expand(24.0);
        let all = texts(&h);
        let digits = all.iter().find(|t| t.words.starts_with("0.00000000000")).expect("the digits").shown();
        let unit = all.iter().find(|t| t.words == "mm" && at.contains(t.at.center())).expect("the unit").at;
        assert!(digits.right() <= unit.left() + 0.5, "{pane}: the digits end at {} and the unit starts at {}", digits.right(), unit.left());
    }
}
