//! The Issues card's fold (#5503, revD slice 10): the bottom card folds to
//! the Issues pill at the lower left of the view, with the counts as text
//! and a glyph ("1 failed · 1 stale · 1 note"). The kit's own collapse
//! button and the card's close both fold it: the card leaves the engine
//! (which remembers its place) and the pill stands. So the counts never
//! leave the screen, and a refusal never hides behind a closed card. A
//! click on the pill puts the card back, open, where it was.
//! The fold is view state: immediate-mode, never a command, never in the
//! project file.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_ui_kit::fold::FoldSide;
use camcraft_ui_kit::pill::{self, PILL_GAP, PILL_HEIGHT, PILL_INSET, PillText};
use solidcraft_panel_layout::Mutation;

use super::engine::{self, Engine};
use super::places;
use crate::egui_app::issues_card;
use crate::egui_app::shell::Tab;
use crate::egui_app::theme::Tokens;
use crate::egui_app::viewcube;
use crate::state::State;

/// The pill's top edge: at the view's lower left, or just over the view's
/// control bar when a narrow view would put the pill beside the bar.
fn pill_top(ui: &egui::Ui, view: egui::Rect, text: &PillText<'_>, pal: &Tokens) -> f32 {
    let low = view.bottom() - PILL_INSET - PILL_HEIGHT;
    let Some(hud) = viewcube::Hud::with_controls(view, false) else { return low };
    // The width the kit's pill takes: its parts, their gap and its padding.
    let font = egui::FontId::proportional(pal.font_row);
    let lead = ui.painter().layout_no_wrap(text.title.to_owned(), font.clone(), pal.text).size().x;
    let line = text.state.map_or(0.0, |st| ui.painter().layout_no_wrap(st.line(), font, pal.text).size().x);
    let want = (lead + line + PILL_PARTS).min(view.width() * PILL_SHARE);
    if view.left() + PILL_INSET + want + PILL_GAP > hud.bar.left() { hud.bar.top() - PILL_GAP - PILL_HEIGHT } else { low }
}

/// The kit pill's padding at both ends and the gap between its two parts.
const PILL_PARTS: f32 = 28.0;
/// The kit pill's largest share of the view width.
const PILL_SHARE: f32 = 0.4;

/// Whether the Issues card shows as its pill: closed, or its card folded.
pub(super) fn is_pilled(engine: &Engine) -> bool {
    let layout = engine.layout();
    !places::is_open(layout, &Tab::Issues) || places::section_of(layout, &Tab::Issues).is_some_and(|s| s.collapsed)
}

/// Once a frame before the cards lay out: a folded Issues card that is
/// alone in its card leaves the engine, so the view takes its room and the
/// pill stands in its place. Returns whether the layout moved.
pub(super) fn settle(engine: &mut Engine) -> Result<bool, String> {
    let Some(instance) = engine::instance_of(&Tab::Issues) else { return Ok(false) };
    let folded_alone = places::section_of(engine.layout(), &Tab::Issues)
        .is_some_and(|s| s.collapsed && s.tabs.len() == 1);
    if !folded_alone {
        return Ok(false);
    }
    engine.apply(vec![Mutation::Close { instance }])?;
    Ok(true)
}

/// Draw the Issues pill at the lower left of the view body while the card
/// is folded, and unfold the card on a click. Returns whether a pill was
/// drawn (false when the card is open or the view has no room).
pub(super) fn pill(ui: &mut egui::Ui, engine: &mut Engine, state: &State, pal: &Tokens) -> Result<bool, String> {
    if !is_pilled(engine) {
        return Ok(false);
    }
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    let view = egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
    if !view.is_positive() {
        return Ok(false);
    }
    let mut line = issues_card::rows::Counts::of(state).chip();
    // #5504: the running job and its progress follow the counts, so a
    // narrow pill cuts the job's words, never a failed count.
    if let Some(job) = issues_card::jobs::pill_text(state) {
        line.text = if line.text.is_empty() { job } else { format!("{} \u{b7} {job}", line.text) };
    }
    let text = PillText { title: Tab::Issues.title(), subject: None, state: Some(&line) };
    let top = pill_top(ui, view, &text, pal);
    let id = egui::Id::unique("issues-fold-pill");
    let Some(resp) = pill::fold_pill(ui, view, FoldSide::Left, top, id, &text, pal) else { return Ok(false) };
    if resp.clicked() {
        places::show(engine, &Tab::Issues)?;
        ui.ctx().request_repaint();
    }
    Ok(true)
}
