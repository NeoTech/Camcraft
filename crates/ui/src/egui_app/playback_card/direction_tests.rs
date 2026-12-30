//! Gate map: playback controls for restarting in either direction.
//! Provenance: CamCraft's own playhead and AccessKit harness.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{PAUSE, PLAY, PLAY_REVERSE, Sim, play_button};
use crate::egui_app::test_harness::Harness;

fn transport(t: f64, reverse: bool, held: bool) -> Harness<'static, Sim> {
    let mut h = Harness::builder().build_ui_state(
        move |ui, sim: &mut Sim| play_button(ui, sim, 4.0, reverse, held),
        Sim { t, playing: false, ..Sim::new() },
    );
    h.run();
    h
}

#[test]
fn play_restarts_only_at_the_endpoint_for_its_direction() {
    for (reverse, label, start, end) in [(false, PLAY, 0.0, 4.0), (true, PLAY_REVERSE, 4.0, 0.0)] {
        for (t, expected) in [(end, start), (start, start), (1.25, 1.25)] {
            let mut h = transport(t, reverse, false);
            h.get_by_role_and_label(Role::Button, label).click();
            h.run();
            assert!(h.state().playing);
            assert_eq!(h.state().t, expected);
            h.get_by_role_and_label(Role::Button, PAUSE).click();
            h.run();
            assert!(!h.state().playing);
            assert_eq!(h.state().t, expected);
        }
    }
}

#[test]
fn calculation_blocks_restart_but_allows_resuming_in_place() {
    for (reverse, label, end) in [(false, PLAY, 4.0), (true, PLAY_REVERSE, 0.0)] {
        let h = transport(end, reverse, true);
        assert!(h.get_by_role_and_label(Role::Button, label).accesskit_node().is_disabled());
        let mut h = transport(1.0, reverse, true);
        h.get_by_role_and_label(Role::Button, label).click();
        h.run();
        assert!(h.state().playing);
        assert_eq!(h.state().t, 1.0);
    }
}
