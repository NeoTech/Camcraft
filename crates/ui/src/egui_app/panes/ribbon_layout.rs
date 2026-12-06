//! The ribbon's pure layout math: cell rects, captions, dividers and the
//! door dropdown rows, split from panes.rs (#4393); our own design notes.

use egui::{Rect, Vec2};

use camcraft_app::operation;

use crate::egui_app::layout;
use crate::egui_app::theme::Tokens;

use super::cmd::{Cmd, Group};

// The cell box is tokens, not constants (M6.1 A): `Tokens::cell_w`/
// `cell_h` - icon over caption, ribbon.rs's cell: glyph + 2 + one line,
// so the PNG and the painted fallback occupy the same box; the 11.5 px
// label needs 35, and shell.rs's ribbon height follows the token
// (`theme::ribbon_h`). GAP/PAD_H stay literals: the ribbon's own
// rhythm, not a theme knob. #4498: the cell painter reads GAP too
// (`ribbon_cell::CAPTION_BLEED`).
pub(in crate::egui_app) const GAP: f32 = 4.0;
const PAD_H: f32 = 8.0;
/// The narrowest button before a section folds: the kit ribbon's own
/// (`solidcraft_ui_kit::ribbon::BUTTON_MIN_WIDTH`, #5500).
pub(in crate::egui_app) const BUTTON_MIN_W: f32 = solidcraft_ui_kit::ribbon::BUTTON_MIN_WIDTH;

/// One laid-out ribbon cell: which command, where, and its id salt.
/// A flat index salt (was `(group, index)`) - the value only has to be
/// stable across frames for hover bookkeeping, and the flat list is
/// what the gesture tests can reach.
pub(in crate::egui_app) struct Cell {
    pub cmd: Cmd,
    pub rect: Rect,
    pub salt: usize,
}

/// One folded section's dropdown, pure geometry (M6.2): the More button
/// that owns it and its hidden kinds' row rects, all in GLOBAL
/// coordinates - so the layout math is testable (and the reach of every
/// kind provable) without a frame, and the draw only relocates it into
/// its Area. Rows are in registry order, the same order the section
/// drew before it folded.
pub(in crate::egui_app) struct Drop {
    pub section: operation::Section,
    pub button: Rect,
    pub rows: Vec<(Cmd, Rect)>,
}

/// The dropdown's own rhythm (ribbon constants law): wide enough for
/// the longest registry label, rows one theme row tall.
/// What one layout pass answers: cells to draw, group captions (mid x,
/// title), divider x's, and the doors with their dropdown rows.
pub(in crate::egui_app) type RibbonGeom = (Vec<Cell>, Vec<(f32, f32, &'static str)>, Vec<f32>, Vec<Drop>);

/// The ribbon's layout math, pure: a plan (one workflow tab's groups,
/// `workflow::tab_plan`) and the card give back cell rects, group captions
/// (centre x, width, title), the divider x's between groups, and one
/// `Drop` per folded section. `ribbon` draws exactly this, and the tests
/// click through it - one source of truth for where each command lives.
///
/// The fit law (#5500, revD): each tab shows its own groups, so a
/// section's kinds stand inline on their tab. The cells share the card's
/// width, from the theme's `cell_w` down to the kit's narrowest button
/// (`BUTTON_MIN_W`). Only when the row does not fit at that width does the
/// tail of a section fold behind its labeled door ("More"), whose
/// dropdown lists every kind behind it; fixed commands never fold. If the
/// fixed commands and the doors still do not fit, trailing groups fold
/// into the `"»"` overflow menu.
#[cfg(test)]
pub(in crate::egui_app) fn ribbon_cells(strip: Rect, pal: &Tokens, plan: &[Group]) -> RibbonGeom {
    ribbon_layout_with_overflow(strip, pal, plan).0
}

pub(in crate::egui_app) fn ribbon_layout_with_overflow(
    strip: Rect,
    pal: &Tokens,
    plan: &[Group],
) -> (RibbonGeom, Option<(Rect, Vec<Group>)>) {
    const FLOOR_W: f32 = 40.0;
    const BUILD_BADGE_W: f32 = 310.0;
    let group_slots = |g: &Group| -> usize {
        if g.section.is_some() {
            usize::from(!g.cells.is_empty())
        } else {
            g.cells.len()
        }
    };
    let fit_count = (1..=plan.len())
        .rev()
        .find(|&k| {
            let has_overflow = k < plan.len();
            let tg = k + usize::from(has_overflow);
            let tc: usize = plan[..k].iter().map(group_slots).sum::<usize>() + usize::from(has_overflow);
            let ov = 2.0 * PAD_H + (tc.saturating_sub(tg)) as f32 * GAP + (tg.saturating_sub(1)) as f32 * (GAP + 2.0);
            ov + tc as f32 * FLOOR_W <= strip.width()
        })
        .unwrap_or(1.min(plan.len()));
    let fitted = &plan[..fit_count];
    let overflow_groups: Vec<Group> = plan[fit_count..].to_vec();
    let has_overflow = !overflow_groups.is_empty();
    let n_groups = fitted.len() + usize::from(has_overflow);
    let fixed: usize = fitted.iter().filter(|g| g.section.is_none()).map(|g| g.cells.len()).sum();
    let kinds: usize = fitted.iter().filter(|g| g.section.is_some()).map(|g| g.cells.len()).sum();
    let extra = usize::from(has_overflow);
    let overhead = |n_cells: usize| {
        2.0 * PAD_H
            + n_cells.saturating_sub(n_groups) as f32 * GAP
            + n_groups.saturating_sub(1) as f32 * (GAP + 2.0)
    };
    let need = |n_cells: usize, w: f32| overhead(n_cells) + n_cells as f32 * w;
    let all = fixed + kinds + extra;
    // The build label takes the largest of its three sizes that leaves
    // every cell at full width, else none: the buttons come first.
    let badge_w = [BUILD_BADGE_W, 165.0, 75.0]
        .into_iter()
        .find(|w| strip.width() >= need(all, pal.cell_w) + *w)
        .unwrap_or(0.0);
    let room = strip.width() - badge_w;
    // How many kinds stand inline: every one when the row fits at the
    // narrowest button, else as many as fit beside one door per section.
    let doors = fitted.iter().filter(|g| g.section.is_some() && !g.cells.is_empty()).count();
    let mut inline = kinds;
    if room < need(all, BUTTON_MIN_W) {
        while inline > 0 && room < need(fixed + inline + doors + extra, BUTTON_MIN_W) {
            inline -= 1;
        }
    }
    // Each section group keeps its head inline, in plan order, until the
    // inline budget is spent; the rest is its folded tail.
    let mut budget = inline;
    let groups: Vec<(&Group, Vec<Cmd>, Vec<Cmd>)> = fitted
        .iter()
        .map(|g| match g.section {
            Some(_) => {
                let k = budget.min(g.cells.len());
                budget -= k;
                (g, g.cells[..k].to_vec(), g.cells[k..].to_vec())
            }
            None => (g, g.cells.clone(), Vec::new()),
        })
        .collect();
    let n_cells: usize = groups
        .iter()
        .map(|(_, shown, hidden)| shown.len() + usize::from(!hidden.is_empty()))
        .sum::<usize>()
        + extra;
    let overhead = overhead(n_cells);
    let hi = pal.cell_w.max(FLOOR_W);
    let cell_w = ((strip.width() - overhead - badge_w) / n_cells.max(1) as f32)
        .clamp(FLOOR_W, hi);
    // The cells start below the tab row and its gap, both theme tokens.
    let cell_top = strip.top() + pal.ribbon_tab_h + pal.ribbon_cell_top_gap;
    let mut cells = Vec::new();
    let mut captions = Vec::new();
    let mut dividers = Vec::new();
    let mut drops = Vec::new();
    let mut x = strip.left() + PAD_H;
    let mut salt = 0usize;
    for (gi, (group, shown, hidden)) in groups.iter().enumerate() {
        let start = x;
        let mut draw = |cmd: Cmd, x: &mut f32, cells: &mut Vec<Cell>| {
            cells.push(Cell {
                cmd,
                rect: Rect::from_min_size(
                    egui::Pos2::new(*x, cell_top),
                    Vec2::new(cell_w, pal.cell_h),
                ),
                salt: {
                    salt += 1;
                    salt - 1
                },
            });
            *x += cell_w + GAP;
        };
        for c in shown {
            draw(*c, &mut x, &mut cells);
        }
        // Only section groups ever carry a hidden tail (the fit law
        // folds nothing else), so the `section` test is a type guard.
        if let (Some(section), true) = (group.section, !hidden.is_empty()) {
            // The section's door stands at the end of its inline run,
            // and owns the dropdown of everything behind it.
            let button = Rect::from_min_size(
                egui::Pos2::new(x, cell_top),
                Vec2::new(cell_w, pal.cell_h),
            );
            let g = pal.dropdown();
            let width = g.fit_width(g.menu_width, strip.width());
            let left = g.fit_left(button.left(), strip, width);
            let row_h = pal.row_height;
            let rows = hidden
                .iter()
                .enumerate()
                .map(|(k, c)| {
                    (
                        *c,
                        Rect::from_min_size(
                            egui::Pos2::new(
                                left,
                                button.bottom() + g.gap + k as f32 * row_h,
                            ),
                            Vec2::new(width, row_h),
                        ),
                    )
                })
                .collect();
            drops.push(Drop {
                section,
                button,
                rows,
            });
            cells.push(Cell {
                cmd: Cmd::More(section),
                rect: button,
                salt: {
                    salt += 1;
                    salt - 1
                },
            });
            x += cell_w + GAP;
        }
        x -= GAP;
        // The caption owns its group's span and GAP / 2 of each divider gap
        // (the gap is GAP + 2, so two neighbours keep 2 px apart). The
        // dividers stop above the caption row (ribbon_strip), so the bleed
        // meets no hairline. With the SolidCraft caption face, DRILLING
        // needs that bleed under its one cell at 1366 px (#659, PR 4); the
        // cell labels bleed the same way (`ribbon_cell::CAPTION_BLEED`).
        captions.push(((start + x) * 0.5, (x - start).max(0.0) + GAP, group.title));
        if gi + 1 < n_groups {
            x += GAP + 2.0;
            dividers.push(x - (GAP + 2.0) / 2.0 - 1.0);
        }
    }
    let overflow = if has_overflow {
        let rect = Rect::from_min_size(egui::Pos2::new(x, cell_top), Vec2::new(cell_w, pal.cell_h));
        Some((rect, overflow_groups))
    } else {
        None
    };
    ((cells, captions, dividers, drops), overflow)
}

/// The View door's rows under `button` in `strip` - the one geometry the
/// draw and the tests share.
pub(in crate::egui_app) fn view_rows_of(
    button: Rect,
    strip: Rect,
    pal: &Tokens,
) -> Vec<(layout::ViewRow, Rect)> {
    let g = pal.dropdown();
    let width = g.fit_width(g.menu_width, strip.width());
    layout::view_rows(button, strip, pal.row_height, width, g.gap)
}
