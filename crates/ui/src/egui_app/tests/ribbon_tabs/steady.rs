//! Nothing on the bars moves or touches: a click on Setup moves no button of the ribbon, and the
//! arrow of the Display button stands free of its word.
//! Gate map: covers ui::egui_app::panes::ribbon_row, ui::egui_app::viewport_bar.
//! Provenance: our own tests over our own bars; no vendor material.

use super::*;
use crate::egui_app::viewport_bar::{DISPLAY_W, DISPLAY_WORD, NAV_PX};

/// A click on Setup makes the next setup and gives the group its name. No button moves under the
/// pointer, at each width, also when a setup of another name or of ten and more is active.
#[test]
fn a_click_on_setup_moves_no_button_of_the_ribbon() {
    for width in [1024.0, 1366.0, 1920.0] {
        let mut h = Harness::builder().with_size(Vec2::new(width, 768.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(3);
        let places = |h: &Harness<'static, ShellUi>| drawn(h).cells.iter().map(|c| (c.cmd, c.rect)).collect::<Vec<_>>();
        let was = places(&h);
        assert!(was.len() > 5, "{width}: {was:?}");
        for n in 0..11 {
            let at = was.iter().find(|(c, _)| *c == Cmd::Setups).expect("the Setup button").1.center();
            h.drag_at(at);
            h.drop_at(at);
            h.run_steps(4);
            assert!(camcraft_app::setup::names(&h.state().state.world).len() > n, "{width}: the click makes a setup");
            assert_eq!(places(&h), was, "{width}: after click {}", n + 1);
        }
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some("Second side of the bearing housing".into()), datum_from: None });
        h.run_steps(4);
        assert_eq!(places(&h), was, "{width}: with a long name");
    }
}

#[test]
fn the_arrow_of_display_stands_free_of_the_word() {
    let mut h = shell_harness();
    h.run_steps(3);
    let word = card_walk::texts(&h).into_iter().filter(|t| t.words == DISPLAY_WORD).map(|t| t.at.width()).fold(0.0, f32::max);
    assert!(word > 30.0, "the word is drawn: {word}");
    // The arrow is 6 points wide, 9 from the end to its middle.
    let gap = (DISPLAY_W - 12.0) - (NAV_PX + word);
    assert!(gap >= 4.0, "{gap} points between the word and the arrow");
}
