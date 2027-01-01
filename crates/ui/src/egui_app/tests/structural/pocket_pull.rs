//! The fit of the tool while a number of the page is pulled: an answer that takes long waits for
//! the end of the pull, and only for that.
//! Gate map: covers ui::pocket_fit_memo and ui::egui_app::issues_card::page_reasons.
//! Provenance: our own tests over real pointer and key events; no vendor material.

use std::time::Duration;

use egui::accesskit::Role;

use super::*;
use crate::egui_app::issues_card::page_reasons::FIT_WAITS;
use crate::height_memo::pocket_fit::takes;
use crate::state::SetupPage;

type H = Harness<'static, ShellUi>;

const LEAVE: &str = "Stock to leave";
const LONG: Duration = Duration::from_millis(500);

fn says_it_waits(h: &H) -> bool {
    painted(h).iter().any(|(text, _)| text.contains(FIT_WAITS))
}

fn leave(h: &H) -> f64 {
    let OpParams::Pocket { stock_to_leave, .. } = h.state().state.op_ui.params else { panic!("a pocket") };
    stock_to_leave
}

fn button(h: &mut H, at: egui::Pos2, pressed: bool) {
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
}

/// Press on the field and pull it by `points`, and keep the button down. Gives where the pointer is.
fn pull(h: &mut H, points: f32) -> egui::Pos2 {
    let mut at = h.query_all_by_role_and_label(Role::SpinButton, LEAVE).next().expect("the field").rect().center();
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(2);
    button(h, at, true);
    for _ in 0..6 {
        at.y -= points / 6.0;
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(1);
    }
    at
}

/// A page whose answers take `took`, with the group of the field open.
fn page(stored: f64, took: Duration) -> H {
    takes(took);
    let mut h = pocket_of_12(stored);
    let st = &mut h.state_mut().state;
    for (section, _) in crate::egui_app::op_page::names_of(OpType::Pocket) {
        st.op_groups.set_open(OpType::Pocket, section, true);
    }
    h.set_size(Vec2::new(1280.0, 3000.0));
    h.run_steps(5);
    // The answer of the page as it stands now is one of this cost.
    if let OpParams::Pocket { stock_to_leave, .. } = &mut h.state_mut().state.op_ui.params {
        *stock_to_leave = stored + 0.001;
    }
    h.run_steps(3);
    h
}

/// A short answer is live: the warning comes in the frame in which the number gets too large.
#[test]
fn a_short_answer_is_made_in_each_frame_of_a_pull() {
    let mut h = page(0.0, Duration::from_millis(8));
    let before = builds();
    let at = pull(&mut h, 40.0);
    assert!(leave(&h) > 1.0, "{}", leave(&h));
    assert!(builds() > before + 2 && !says_it_waits(&h), "{} builds", builds() - before);
    assert!(told_warning(&h).is_some());
    button(&mut h, at, false);
}

/// A long one waits while the button is down, and the page says so; a warning that stood stays.
#[test]
fn a_long_answer_waits_for_the_end_of_the_pull() {
    let mut h = page(0.0, LONG);
    assert_eq!(told_warning(&h), None);
    let before = builds();
    let at = pull(&mut h, 40.0);
    assert!(leave(&h) > 1.0, "{}", leave(&h));
    assert_eq!(builds(), before, "no answer is made while the number is pulled");
    assert!(says_it_waits(&h), "one line says it");
    assert_eq!(told_warning(&h), None);
    button(&mut h, at, false);
    assert_eq!(builds(), before + 1, "the frame of the release makes it");
    h.run_steps(1);
    assert!(told_warning(&h).is_some() && !says_it_waits(&h));

    let mut h = page(1.5, LONG);
    assert!(told_warning(&h).is_some());
    let before = builds();
    let at = pull(&mut h, -40.0);
    assert_eq!(builds(), before);
    assert!(told_warning(&h).is_some() && !says_it_waits(&h), "the last warning stands");
    button(&mut h, at, false);
    h.run_steps(1);
    assert!(builds() > before);
}

/// Each way in which a pull ends gives the answer at once.
#[test]
fn each_end_of_a_pull_gives_the_answer() {
    type End = (&'static str, fn(&mut H, egui::Pos2));
    let ends: [End; 7] = [
        ("the release", |h, at| h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE })),
        ("the release outside the window", |h, _| {
            let at = egui::pos2(-50.0, -50.0);
            h.event(egui::Event::PointerMoved(at));
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        }),
        ("Esc", |h, _| h.key_press(Key::Escape)),
        ("the pointer is gone", |h, _| h.event(egui::Event::PointerGone)),
        ("the window lost the keys", |h, _| {
            h.input_mut().focused = false;
            h.event(egui::Event::WindowFocused(false));
        }),
        ("the page of the setup and back", |h, _| {
            crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode(String::new(), SetupPage::Settings));
            h.run_steps(3);
            crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("P1".into()));
            h.run_steps(2);
        }),
        ("a number that is typed by an agent", |h, at| {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
            if let OpParams::Pocket { stock_to_leave, .. } = &mut h.state_mut().state.op_ui.params {
                *stock_to_leave = 2.0;
            }
        }),
    ];
    for (what, end) in ends {
        let mut h = page(0.0, LONG);
        let before = builds();
        let at = pull(&mut h, 40.0);
        assert!(says_it_waits(&h) && builds() == before, "{what}: it waits");
        end(&mut h, at);
        h.run_steps(1);
        assert!(builds() > before, "{what}: the answer is made in the same frame");
        h.run_steps(2);
        assert!(!says_it_waits(&h), "{what}: nothing waits");
        if leave(&h) > 1.0 {
            assert!(told_warning(&h).is_some(), "{what}: the warning is there");
        }
    }
}

/// Another operation or another document in the middle of a pull gets its own answer at once.
#[test]
fn another_page_in_a_pull_gets_its_own_answer() {
    let mut h = page(0.0, LONG);
    let params = h.state().state.op_ui.params.clone();
    h.state_mut().state.run(CommandKind::CreateOperation { name: "P2".into(), tool: "EM-1000-4FL".into(), src: SrcRef::Stock, params });
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("P1".into()));
    h.run_steps(4);
    let before = builds();
    pull(&mut h, 40.0);
    assert!(builds() == before && says_it_waits(&h));
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("P2".into()));
    h.run_steps(2);
    assert_eq!(h.state().state.op_ui.name, "P2");
    assert!(builds() > before && !says_it_waits(&h), "the other operation does not wait");

    let mut h = page(0.0, LONG);
    pull(&mut h, 40.0);
    assert!(says_it_waits(&h));
    h.state_mut().state.new_document();
    h.run_steps(2);
    assert!(!says_it_waits(&h) && told_warning(&h).is_none(), "the other document has no pocket");
}

/// A typed number never waits.
#[test]
fn a_typed_number_gets_its_answer_at_once() {
    let mut h = page(0.0, LONG);
    h.query_all_by_role_and_label(Role::SpinButton, LEAVE).next().expect("the field").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.query_all_by_role_and_label(Role::SpinButton, LEAVE).next().expect("the field").type_text("1.5");
    h.run_steps(2);
    let before = builds();
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert!(builds() > before && !says_it_waits(&h));
    assert!(told_warning(&h).is_some());
}

/// Generate does not read the advice: with the button still down it refuses by itself.
#[test]
fn generate_refuses_in_the_middle_of_a_pull() {
    let mut h = page(0.0, LONG);
    pull(&mut h, 40.0);
    assert!(says_it_waits(&h), "the page does not know it yet");
    h.state_mut().state.run(CommandKind::GenerateOperation("P1".into()));
    h.run_steps(5);
    let rows: Vec<String> = crate::egui_app::issues_card::rows::collect(&h.state().state).into_iter().map(|r| r.cause).collect();
    let refused = |w: &String| w.contains("narrower than the tool") && !w.contains("Generate will refuse");
    assert!(rows.iter().any(refused) || refused(&h.state().state.status.to_string()), "{} / {rows:?}", *h.state().state.status);
}
