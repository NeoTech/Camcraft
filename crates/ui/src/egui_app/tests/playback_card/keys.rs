//! The keyboard seek of the playback card's timeline (#5506).
//! Provenance: our own regression tests; nothing from vendor material.

use egui::accesskit::Role;

use super::*;

#[test]
fn the_arrow_keys_seek_the_focused_bar() {
    let mut h = line(10.0);
    h.run();
    h.get_by_role_and_label(Role::Slider, SCRUB_NAME).focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!((h.state().sim.t - 11.0).abs() < 1e-9, "Right moves one second, got {}", h.state().sim.t);
    h.key_press(egui::Key::ArrowLeft);
    h.key_press(egui::Key::ArrowLeft);
    h.run();
    assert!((h.state().sim.t - 9.0).abs() < 1e-9, "Left moves back, got {}", h.state().sim.t);
}

#[test]
fn a_keyboard_seek_stays_inside_the_program_and_is_held_with_the_stock_removal() {
    assert_eq!(timeline::seek_by(0.0, -5.0, 100.0), 0.0);
    assert_eq!(timeline::seek_by(99.5, 10.0, 100.0), 100.0);
    assert_eq!(timeline::seek_by(f64::NAN, 1.0, 100.0), 1.0);
    assert_eq!(timeline::seek_by(5.0, 1.0, -3.0), 0.0);
    assert_eq!(timeline::key_seek(|m, k| m == egui::Modifiers::SHIFT && k == egui::Key::ArrowRight), 10.0);
    assert_eq!(timeline::key_seek(|_, _| false), 0.0);
    // Held: the stock removal is calculated; the playhead stays.
    let sc = three();
    let starts = OpStarts::of(&sc);
    let mut h = Harness::builder().with_size(Vec2::new(600.0, 60.0)).build_ui_state(
        |ui, l: &mut Line| {
            let pal = crate::egui_app::theme::current();
            let bar = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), Vec2::new(560.0, 6.0));
            let names = egui::Rect::from_min_size(egui::pos2(20.0, 32.0), Vec2::new(560.0, 16.0));
            timeline::draw(ui, Rows { bar, names, show_names: true }, &mut l.sim, &l.sc, &l.starts, true, &pal);
        },
        Line { sim: Sim { t: 10.0, playing: false, speed: 1.0 }, sc, starts },
    );
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(h.state().sim.t, 10.0, "a held playhead does not seek");
}
