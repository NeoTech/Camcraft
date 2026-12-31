//! Single-move transport for both generated toolpaths and NC playback.
//! Provenance: our own search over CamCraft's cumulative segment times.

use egui::{Key, Modifiers, Ui};

use crate::state::Sim;

use super::glyphs::{self, Glyph};

/// Zero is implicit. Each end is also the next move's start. Use strict
/// neighbours so repeated timestamps cannot trap the cursor, and no
/// tolerance can swallow a short move. Two binary searches per card.
fn boundary(ends: &[f64], t: f64, next: bool) -> Option<f64> {
    let total = *ends.last()?;
    if !total.is_finite() || !(0.0..=total).contains(&t) {
        return None;
    }
    if next {
        ends.get(ends.partition_point(|&end| end <= t)).copied()
    } else if t > 0.0 {
        let earlier = ends.partition_point(|&end| end < t);
        Some(ends[..earlier].last().copied().unwrap_or(0.0))
    } else {
        None
    }
}

/// Keep the shortcuts even when the card has no room for the buttons.
pub(super) fn step(ui: &mut Ui, sim: &mut Sim, ends: &[f64], held: bool, next: bool, visible: bool) {
    let (label, glyph, key) =
        if next { ("Next move", Glyph::NextMove, Key::Period) } else { ("Previous move", Glyph::PreviousMove, Key::Comma) };
    let target = boundary(ends, sim.t, next);
    let live = !held && target.is_some();
    let tip = match (held, target, next) {
        (true, _, _) => "Available when the stock removal is calculated",
        (_, None, true) => "At the end of the program",
        (_, None, false) => "At the start of the program",
        (_, Some(_), true) => "Pause at the end of this move\tPeriod",
        (_, Some(_), false) => "Pause at this move's start or the previous start\tComma",
    };
    let clicked = visible && glyphs::button(ui, glyph, label, tip, live, false).clicked();
    let pressed = live
        && ui.memory(|m| m.focused().is_none())
        && ui.input_mut(|i| i.modifiers.is_none() && i.consume_key(Modifiers::NONE, key));
    if live
        && (clicked || pressed)
        && let Some(t) = target
    {
        sim.t = t;
        sim.playing = false;
        // The viewport and earlier transport buttons may already have drawn.
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;
    use crate::egui_app::test_harness::Harness;

    const ENDS: &[f64] = &[0.0, 1.0, 1.0, 2.0, 4.0, 4.0];

    #[test]
    fn steps_go_to_distinct_move_boundaries_without_rounding() {
        for (t, prev, next) in [
            (0.0, None, Some(1.0)),
            (0.5, Some(0.0), Some(1.0)),
            (1.0, Some(0.0), Some(2.0)),
            (1.5, Some(1.0), Some(2.0)),
            (2.0, Some(1.0), Some(4.0)),
            (4.0, Some(2.0), None),
        ] {
            assert_eq!(boundary(ENDS, t, false), prev);
            assert_eq!(boundary(ENDS, t, true), next);
        }
        let short = 1.0 + f64::EPSILON;
        assert_eq!(boundary(&[1.0, short, 2.0], 1.0, true), Some(short));
        for next in [false, true] {
            assert_eq!(boundary(&[], 0.0, next), None);
            assert_eq!(boundary(&[0.0], 0.0, next), None);
            assert_eq!(boundary(ENDS, f64::NAN, next), None);
        }
    }

    fn controls(t: f64, held: bool, visible: bool) -> Harness<'static, Sim> {
        let mut h = Harness::builder().build_ui_state(
            move |ui, sim: &mut Sim| {
                step(ui, sim, ENDS, held, false, visible);
                step(ui, sim, ENDS, held, true, visible);
            },
            Sim { t, ..Sim::new() },
        );
        h.run();
        h
    }

    #[test]
    fn named_buttons_pause_and_disable_at_the_ends() {
        let mut h = controls(0.0, false, true);
        assert!(h.get_by_role_and_label(Role::Button, "Previous move").accesskit_node().is_disabled());
        for t in [1.0, 2.0, 4.0] {
            h.get_by_role_and_label(Role::Button, "Next move").click();
            h.run();
            assert_eq!(h.state().t, t);
            assert!(!h.state().playing);
        }
        assert!(h.get_by_role_and_label(Role::Button, "Next move").accesskit_node().is_disabled());
        h.get_by_role_and_label(Role::Button, "Previous move").click();
        h.run();
        assert_eq!(h.state().t, 2.0);
    }

    #[test]
    fn shortcuts_survive_a_narrow_card_and_respect_stock_holds() {
        for (key, t) in [(Key::Comma, 1.0), (Key::Period, 2.0)] {
            let mut slim = controls(1.5, false, false);
            assert!(slim.query_by_role_and_label(Role::Button, "Previous move").is_none());
            slim.key_press(key);
            slim.run();
            assert_eq!(slim.state().t, t);
            assert!(!slim.state().playing);
            let mut held = controls(1.5, true, true);
            for name in ["Next move", "Previous move"] {
                assert!(held.get_by_role_and_label(Role::Button, name).accesskit_node().is_disabled());
            }
            held.key_press(key);
            held.run();
            assert_eq!(held.state().t, 1.5);
            assert!(held.state().playing);
        }
    }

    #[test]
    fn slow_rates_keep_their_fraction_in_the_speed_box_and_clock() {
        for (speed, text) in [(0.25, "0.25×"), (0.5, "0.5×")] {
            assert!(super::super::SPEEDS.contains(&speed));
            assert_eq!(super::super::speed_text(speed), text);
            let mut sim = Sim { speed, ..Sim::new() };
            sim.advance(1.0, 4.0);
            assert_eq!(sim.t, speed);
        }
    }
}
