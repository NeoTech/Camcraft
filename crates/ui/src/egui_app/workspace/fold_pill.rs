//! Fold pills (#5230, revD slice 4 of #4245): each folded side pane shows
//! as a pill at its own top corner of the view - the Browser at the left,
//! Properties at the right, under the view cube. The pill names the pane,
//! the open operation (Properties shows the operation alone, revD) and the
//! pane's state as text with a glyph (`fold_state`). A click on it unfolds the pane. The fold stays
//! view state (#4483): no command, nothing in the history or the project
//! file. When the view has no room for a pill, the pane keeps its chip.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_ui_kit::fold::FoldSide;
use camcraft_ui_kit::pill::{self, PILL_GAP, PILL_HEIGHT, PILL_INSET, PillText};
use egui_dock::DockState;

use super::{fold, fold_state};
use crate::egui_app::shell::Tab;
use crate::egui_app::theme::Tokens;
use crate::egui_app::viewcube;

/// The top of the first pill on `side` of the view body `view`: under the
/// view cube at the right, where the cube stands.
fn first_top(view: egui::Rect, side: FoldSide) -> f32 {
    let cube = match side {
        FoldSide::Left => None,
        FoldSide::Right => viewcube::Hud::with_controls(view, false).map(|h| h.cube),
    };
    cube.map_or(view.top() + PILL_INSET, |c| c.bottom() + PILL_GAP)
}

/// Draw the pill of each folded side pane after the dock drew, and unfold
/// the pane whose pill (or fallback chip) the user clicked. Only a folded
/// pane reads its state, so an open dock pays nothing here.
/// Returns whether each folded pane got its pill (true when none is
/// folded): the fold law then lets a folded pane take no room (revD).
pub(super) fn pills(ui: &mut egui::Ui, dock: &mut DockState<Tab>, state: &mut crate::state::State, pal: &Tokens, tab_bar: f32) -> bool {
    let folded = fold::folded_side_panes(dock);
    let before = state.left_pill_bottom;
    state.left_pill_bottom = None;
    if folded.is_empty() {
        if before.is_some() {
            ui.ctx().request_repaint();
        }
        return true;
    }
    let mut all_fit = true;
    // The view body the viewport drew this frame (the dock drew first).
    let ([x0, y0], [x1, y1]) = state.viewport_rect;
    let body = egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
    let view = fold::viewport_leaf(dock).filter(|leaf| leaf.expand(1.0).contains_rect(body) && body.is_positive()).map(|_| body);
    let mut tops = view.map(|v| (first_top(v, FoldSide::Left), first_top(v, FoldSide::Right)));
    let mut ask: Option<Tab> = None;
    for (tab, pane, side) in folded {
        let line = fold_state::of(state, &tab);
        let subject = fold_state::subject(state, &tab);
        let text = PillText { title: tab.title(), subject: subject.as_deref(), state: line.as_ref() };
        let id = egui::Id::unique(("pane-fold-pill", tab.title()));
        let drawn = match (view, tops.as_mut()) {
            (Some(v), Some((left, right))) => {
                let top = if side == FoldSide::Left { left } else { right };
                let resp = pill::fold_pill(ui, v, side, *top, id, &text, pal);
                if let Some(r) = &resp {
                    *top += PILL_HEIGHT + PILL_GAP;
                    if side == FoldSide::Left {
                        state.left_pill_bottom = Some(r.rect.bottom());
                    }
                }
                resp.map(|r| r.clicked())
            }
            _ => None,
        };
        all_fit &= drawn.is_some();
        let clicked = match drawn {
            Some(clicked) => clicked,
            None => fold::chip(ui, pane, &tab, line.as_ref(), pal, tab_bar),
        };
        if clicked {
            ask = Some(tab);
        }
    }
    if before != state.left_pill_bottom {
        // The heights key card reads the pill's place: draw it again.
        ui.ctx().request_repaint();
    }
    if let Some(tab) = ask {
        fold::unfold(dock, &mut state.pane_folds, &tab);
        ui.ctx().request_repaint();
    }
    all_fit
}

/// The top of the view's first left-hand overlay (the heights key card,
/// #5231): `inset` below the view's top edge (revD: 20 px) when no left
/// pill stands, and `PILL_GAP` below the lowest left pill when one does.
/// `pill_bottom` is `State::left_pill_bottom`, which `pills` writes from
/// the rect it drew, so the card and the pill share one geometry.
#[must_use]
pub(crate) fn below_left_pill(view: egui::Rect, inset: f32, pill_bottom: Option<f32>) -> f32 {
    let top = view.top() + inset;
    pill_bottom.filter(|b| b.is_finite()).map_or(top, |b| top.max(b + PILL_GAP))
}
