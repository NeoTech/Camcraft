//! The viewport pick of the 2D Contour's stated tab positions (#7882).
//! Armed from the Contour page's Passes group, each click on a part or
//! stock face, edge or corner adds one position, the click's model
//! `(x, y)`, to the page draft (`picks.tabs`). The tab count is the number
//! of stated positions, so every edit here keeps the two equal. Apply /
//! Generate commit the draft through `EditOperationParams`, undoable like
//! any parameter edit, as the start and exit points of the same page do.
//!
//! What a position means stays the kernel's law
//! (`machining2d::contour_tab_at`): the operation is refused by name at
//! Generate when a position cannot hold a tab. The pick itself refuses only
//! what the kernel's door refuses whatever the geometry (a start point
//! beside stated tabs, a tilted contour, more than 64 positions, a
//! coordinate out of range), and then changes nothing.
//!
//! Provenance: our own viewport pick over general CAM practice (tabs hold a
//! profiled part in its stock); no vendor material consulted.

use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::pick::FeaturePick;
use camcraft_app::units;

use crate::egui_app::op_tabs::SEC_PASSES;
use crate::start_exit_pick::Seg;
use crate::state::{State, UiTarget};

/// Arm the pick; every other viewport collector stands down.
pub fn arm(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::ContourTabs);
    state.op_ui.picks.contour_tabs = true;
    *state.status = "Picking tab positions: click the wall in the viewport where a tab must stand".into();
}

/// Disarm the pick. Only an armed pick had a highlight to clear (#6366).
pub fn disarm(state: &mut State) {
    if std::mem::take(&mut state.op_ui.picks.contour_tabs) {
        state.clear_pick_highlight();
    }
}

/// The page's button: arm, or stop.
pub fn toggle(state: &mut State) {
    if state.op_ui.picks.contour_tabs {
        disarm(state);
        *state.status = "Stopped picking tab positions".into();
    } else {
        arm(state);
    }
}

/// Is a Contour page open in the pane with its Passes group open?
fn page_shown(state: &State) -> bool {
    matches!(state.op_ui.params, OpParams::Contour { .. })
        && !state.op_ui.name.is_empty()
        && state.panels_open.properties
        && state.properties_shown
        && state.section_shown(SEC_PASSES)
        && state.pane_target() == UiTarget::Operation(state.op_ui.name.clone())
}

/// Whether viewport clicks route to the tab position pick now.
#[must_use]
pub fn collecting(state: &State) -> bool {
    state.op_ui.picks.contour_tabs && page_shown(state)
}

/// Each draw of an operation page: a pick whose button is not drawn (the
/// group folded, another kind) is stopped, never left armed out of sight.
pub(crate) fn settle(state: &mut State) {
    if !(matches!(state.op_ui.params, OpParams::Contour { .. }) && state.section_shown(SEC_PASSES)) {
        disarm(state);
    }
}

/// Why the draft's stated positions are refused whatever the geometry, in
/// the kernel's own words where it has them; `None` when the door is open.
#[must_use]
pub fn refusal(params: &OpParams) -> Option<String> {
    let OpParams::Contour { picks, tab_count, tilt, .. } = params else {
        return None;
    };
    if picks.tabs.is_empty() {
        return None;
    }
    if tilt.is_some() {
        return Some("a tab position is not taken on a tilted (3+2) contour yet - clear it or the tilt".into());
    }
    picks.refusal().or_else(|| camcraft_app::machining2d::tab_positions_refusal(*tab_count, picks))
}

/// The tab count of a draft with `picks`: the number of its positions.
fn count_of(picks: &PathPicks) -> u32 {
    u32::try_from(picks.tabs.len()).unwrap_or(u32::MAX)
}

/// Add the position `at` to a contour draft; the tab count follows. The
/// answer is the count of evenly spaced tabs that the first position
/// replaced. A refusal changes nothing.
pub fn add(params: &mut OpParams, at: Point2) -> Result<Option<u32>, String> {
    let mut next = params.clone();
    let OpParams::Contour { picks, tab_count, .. } = &mut next else {
        return Err(format!("{}: a tab position is taken by the 2D Contour only", params.kind().info().label));
    };
    let replaced = (picks.tabs.is_empty() && *tab_count > 0).then_some(*tab_count);
    picks.tabs.push(PathPick::xy(at));
    *tab_count = count_of(picks);
    if let Some(why) = refusal(&next) {
        return Err(why);
    }
    *params = next;
    Ok(replaced)
}

/// Remove position `k` (0-based); the tab count follows. Removing the last
/// one leaves a count of 1: the contour then spaces one tab itself, so an
/// emptied list never cuts the part free without a word.
pub fn remove(params: &mut OpParams, k: usize) {
    if let OpParams::Contour { picks, tab_count, .. } = params
        && k < picks.tabs.len()
    {
        picks.tabs.remove(k);
        *tab_count = count_of(picks).max(1);
    }
}

/// Drop every position and keep the count: the tabs are evenly spaced.
pub fn clear(params: &mut OpParams) {
    if let OpParams::Contour { picks, .. } = params {
        picks.tabs.clear();
    }
}

/// Consume one viewport hit as a new tab position of the draft, or refuse
/// it by name and change nothing.
pub fn take(state: &mut State, found: &FeaturePick) {
    if !state.op_ui.picks.contour_tabs {
        return;
    }
    let at = match crate::start_exit_pick::model_point(state, found, "tab position") {
        Ok(at) => at,
        Err(why) => return state.refuse_drop(why),
    };
    let label = state.op_ui.params.kind().info().label;
    let replaced = match add(&mut state.op_ui.params, at) {
        Ok(replaced) => replaced,
        Err(why) => return state.refuse_drop(format!("{label}: {why}")),
    };
    let u = state.units();
    let n = state.op_ui.params.path_picks().tabs.len();
    let instead = replaced.map_or_else(String::new, |c| format!(", in place of the {c} evenly spaced"));
    *state.status = format!(
        "{label} tab {n}: ({} {u}, {} {u}) on '{}'{instead} - Apply or Generate to commit",
        units::len(at.x, u, 3),
        units::len(at.y, u, 3),
        found.entity,
        u = u.as_str(),
    );
}

/// The screen-space marks of the draft's tab positions, a diamond each, at
/// the operation's Top while the Passes group shows.
#[must_use]
pub(crate) fn marks(state: &State, aspect: f64) -> Vec<Seg> {
    let mut segs = Vec::new();
    let OpParams::Contour { picks, top_z, tilt: None, .. } = &state.op_ui.params else {
        return segs;
    };
    if picks.tabs.is_empty() || !page_shown(state) {
        return segs;
    }
    let Some(op) = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e)) else {
        return segs;
    };
    // A display read (#3161), as the start and exit marks read it.
    let Some(z) = operation::display_heights(|| operation::resolve_height(&state.world, op.setup.as_deref(), Some(&op.src), *top_z)) else {
        return segs;
    };
    let mvp = state.cam.mvp(aspect);
    for p in picks.tabs.iter().map(|k| k.xy).filter(|p| p.x.is_finite() && p.y.is_finite()) {
        crate::vertex_pick::vertex_marker(&mvp, [p.x, p.y, z], aspect, &mut segs);
    }
    segs
}

#[cfg(test)]
#[path = "contour_tab_pick_tests.rs"]
mod tests;
