//! A number field is changed by a drag, and shows it: up is more, down is less, Shift is a
//! tenth of the step, one drag is one step back. The quiet mark at the right end gives way to
//! the words of the field, and a field that cannot be dragged has none.
//! Gate map: covers ui::egui_app::fields::numeric (drag).
//! Provenance: our own tests over real pointer events; no vendor material.

use egui::accesskit::Role;

use camcraft_app::operation::OpParams;
use camcraft_app::units::Unit;

use super::pane_fold::H;
use super::*;
use crate::egui_app::fields;
use crate::egui_app::layout;
use crate::egui_app::op_tabs::SEC_HEIGHTS;

fn page() -> H {
    let mut h = super::contour_page::contour();
    h.set_size(Vec2::new(1366.0, 1800.0));
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(st.op_ui.params.kind(), SEC_HEIGHTS);
    st.op_tab = SEC_HEIGHTS;
    h.run_steps(4);
    h
}

fn stepdown(p: &OpParams) -> f64 {
    let OpParams::Contour { stepdown, .. } = p else { panic!("a contour") };
    *stepdown
}

/// Pull the field `label` by `points`, up for more than 0, with real events.
fn pull(h: &mut H, label: &str, points: f32, modifiers: egui::Modifiers) {
    let from = h.query_all_by_role_and_label(Role::SpinButton, label).next().expect("the field").rect().center();
    let press = |h: &mut H, pos, pressed| {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers });
        h.run_steps(1);
    };
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.event(egui::Event::PointerMoved(from));
    h.run_steps(2);
    press(h, from, true);
    let mut to = from;
    for _ in 0..5 {
        to.y -= points / 5.0;
        h.event(egui::Event::PointerMoved(to));
        h.run_steps(1);
    }
    press(h, to, false);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(2);
}

#[test]
fn up_is_more_down_is_less_and_shift_is_a_tenth() {
    let none = egui::Modifiers::NONE;
    let after = |points: f32, m| {
        let mut h = page();
        let before = stepdown(&h.state().state.op_ui.params);
        pull(&mut h, "Stepdown", points, m);
        stepdown(&h.state().state.op_ui.params) - before
    };
    let (up, down, fine) = (after(20.0, none), after(-5.0, none), after(20.0, egui::Modifiers::SHIFT));
    assert!(up > 1.0, "up by 20 points: {up}");
    assert!(down < 0.0, "down by 5 points: {down}");
    assert!(fine > 0.0 && fine < up * 0.3, "with Shift: {fine} beside {up}");
}

#[test]
fn one_drag_is_one_step_back() {
    let mut h = page();
    let stored = |h: &H| {
        let w = &h.state().state.world;
        stepdown(&model::find_by_name(w, "Contour1").and_then(|e| model::operation_of(w, &e)).expect("op").params)
    };
    let before = stored(&h);
    pull(&mut h, "Stepdown", 20.0, egui::Modifiers::NONE);
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    assert!(stored(&h) > before);
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    assert_eq!(stored(&h), before);
}

/// Two pulls on the page before one Apply are one step back: the page is one draft.
#[test]
fn two_drags_and_one_apply_are_one_step_back() {
    let mut h = page();
    let stored = |h: &H| {
        let w = &h.state().state.world;
        stepdown(&model::find_by_name(w, "Contour1").and_then(|e| model::operation_of(w, &e)).expect("op").params)
    };
    let (before, steps) = (stored(&h), h.state().state.history.done_len());
    pull(&mut h, "Stepdown", 20.0, egui::Modifiers::NONE);
    let first = stepdown(&h.state().state.op_ui.params);
    pull(&mut h, "Stepdown", 10.0, egui::Modifiers::NONE);
    let second = stepdown(&h.state().state.op_ui.params);
    assert!(before < first && first < second, "{before}, then {first}, then {second}");
    assert_eq!((stored(&h), h.state().state.history.done_len()), (before, steps), "nothing is stored before Apply");
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    assert_eq!((stored(&h), h.state().state.history.done_len()), (second, steps + 1), "one Apply is one step");
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    assert_eq!(stored(&h), before, "one undo gives the number before the first pull");
}

/// The small arrows that are painted inside `at`.
fn arrows<S>(h: &Harness<'static, S>, at: egui::Rect) -> Vec<egui::Rect> {
    let mut out = Vec::new();
    for s in &h.output().shapes {
        if let egui::Shape::Path(p) = &s.shape
            && p.closed
            && p.points.len() == 3
        {
            let r = egui::Rect::from_points(&p.points);
            if at.contains_rect(r) {
                out.push(r);
            }
        }
    }
    out
}

/// A field of `width` points in a card, with `word` at its right end.
fn field(width: f32, word: &'static str, enabled: bool) -> Harness<'static, f64> {
    let mut h = Harness::builder().with_size(Vec2::new(500.0, 100.0)).build_ui_state(
        move |ui, v: &mut f64| {
            ui.set_max_width(width);
            layout::card(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    let r = layout::prop_row(ui, "Offset", |ui| fields::num_at(ui, Unit::Millimeters, v));
                    if !word.is_empty() && layout::beside(ui, r.rect, word) == layout::Beside::Inside {
                        layout::beside_short(ui, &r, word, word);
                    }
                });
            });
        },
        25.0,
    );
    h.run_steps(3);
    h
}

#[test]
fn the_mark_gives_way_to_the_words_of_the_field() {
    let mut seen = [0, 0];
    for word in ["", "Z +65.000"] {
        for width in (130..320).step_by(4) {
            let h = field(width as f32, word, true);
            let at = h.get_by_role_and_label(Role::SpinButton, "Offset").rect();
            let marks = arrows(&h, at);
            assert!(marks.is_empty() || marks.len() == 2, "{width}: {marks:?}");
            seen[usize::from(!marks.is_empty())] += 1;
            for t in super::card_walk::texts(&h).into_iter().filter(|t| at.contains(t.at.center())) {
                for m in &marks {
                    assert!(t.at.right() <= m.left(), "{width}: {} ends at {} and the mark is at {m:?}", t.words, t.at.right());
                }
            }
        }
    }
    assert!(seen[0] > 3 && seen[1] > 5, "the walk has fields without and with a mark: {seen:?}");
}

/// The mark goes first: where the number and the word have room and the mark has none beside
/// them, the word stays, clear of the number, and there is no mark.
#[test]
fn the_word_stays_and_the_mark_goes() {
    let mut without = 0;
    for width in (130..320).step_by(2) {
        let h = field(width as f32, "Z +65.000", true);
        let at = h.get_by_role_and_label(Role::SpinButton, "Offset").rect();
        let shown = super::card_walk::texts(&h);
        let inside = |w: &str| shown.iter().find(|t| at.contains(t.at.center()) && t.words.starts_with(w)).map(|t| t.at);
        let (Some(number), Some(word)) = (inside("25.000"), inside("Z +")) else { continue };
        assert!(number.right() < word.left(), "{width}: the number ends at {} and the word starts at {}", number.right(), word.left());
        without += usize::from(arrows(&h, at).is_empty());
    }
    assert!(without > 2, "fields with the word and without the mark: {without}");
}

#[test]
fn only_a_field_that_can_be_dragged_has_the_mark() {
    let marks = |enabled| {
        let h = field(320.0, "", enabled);
        arrows(&h, h.get_by_role_and_label(Role::SpinButton, "Offset").rect()).len()
    };
    assert_eq!((marks(true), marks(false)), (2, 0));
    // A dropdown and the switches have none.
    let h = page();
    let from = h.query_all_by_role_and_label(Role::ComboBox, "From").next().expect("From").rect();
    assert!(arrows(&h, from).is_empty());
}

#[test]
fn a_click_on_the_mark_is_a_click_in_the_field() {
    let mut h = field(320.0, "", true);
    let at = h.get_by_role_and_label(Role::SpinButton, "Offset").rect();
    let mark = arrows(&h, at)[0].center();
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(mark));
        h.event(egui::Event::PointerButton { pos: mark, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
    assert!(h.ctx.memory(|m| m.focused()).is_some(), "the field has the keys");
    assert_eq!(*h.state(), 25.0);
    assert!(arrows(&h, at).is_empty(), "no mark while the number is typed");
}
