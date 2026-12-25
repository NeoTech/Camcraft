//! The Tab positions group of the 2D Contour's Passes group (#7882): the
//! stated positions, each with its X and Y and a remove button, the Pick
//! tabs button of the viewport pick (`crate::contour_tab_pick`), a typed
//! add and a clear. With no position the tabs are evenly spaced by the Tab
//! count and this group says so. Every row edits the page draft; Apply
//! commits it.
//!
//! Provenance: our own UI over general CAM practice (tabs hold a profiled
//! part in its stock); no vendor material or text.

use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{OpParams, sketch_chain_infos};
use egui::Ui;

use crate::contour_tab_pick as pick;
use crate::sheet_tab_pick::{PICK_TABS, STOP_PICKING_TABS};
use crate::state::State;

use super::super::fields::num;
use super::super::layout::{consequence, group, hint, prop_row, small_button};
use super::super::pick_button::pick_button;

/// The group's title, as its tests find it.
pub(crate) const TITLE: &str = "Tab positions";
pub(crate) const ADD: &str = "Add tab position";
pub(crate) const CLEAR: &str = "Clear tab positions";
/// What the group says while no position is stated.
pub(crate) const EVEN: &str = "none stated: the Tab count tabs are spaced evenly round each closed ring";
const SKETCH: &str = "tab positions are not taken on a DXF sketch source yet - clear them and use the Tab count";

/// Draw the group for a Contour draft; other kinds draw nothing.
pub(super) fn rows(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    if !matches!(state.op_ui.params, OpParams::Contour { .. }) {
        return;
    }
    let on_sketch = !sketch_chain_infos(&state.world, &state.op_ui.src()).is_empty();
    group(ui, TITLE, None, |ui| {
        let armed = state.op_ui.picks.contour_tabs;
        let help = "click the wall in the viewport where a tab must stand: each click adds one position";
        if pick_button(ui, armed, if armed { STOP_PICKING_TABS } else { PICK_TABS }).on_hover_text(help).clicked() {
            pick::toggle(state);
        }
        let mut remove = None;
        if let OpParams::Contour { picks, .. } = &mut state.op_ui.params {
            for (k, p) in picks.tabs.iter_mut().enumerate() {
                let n = k + 1;
                prop_row(ui, &format!("Tab {n} X"), |ui| num(ui, u, &mut p.xy.x));
                prop_row(ui, &format!("Tab {n} Y"), |ui| num(ui, u, &mut p.xy.y));
                if small_button(ui, format!("Remove tab {n}")).clicked() {
                    remove = Some(k);
                }
            }
        }
        if let Some(k) = remove {
            pick::remove(&mut state.op_ui.params, k);
        }
        let last = state.op_ui.params.path_picks().tabs.last().map(|p| p.xy);
        if small_button(ui, ADD).on_hover_text("add a position to type: it starts at the last one, or at X0 Y0").clicked()
            && let Err(why) = pick::add(&mut state.op_ui.params, last.unwrap_or(Point2::new(0.0, 0.0)))
        {
            state.refuse_drop(format!("Contour: {why}"));
        }
        if last.is_none() {
            consequence(ui, EVEN);
            return;
        }
        if small_button(ui, CLEAR).on_hover_text("space the tabs evenly again, as many as the Tab count").clicked() {
            pick::clear(&mut state.op_ui.params);
        }
        hint(ui, "one tab is centred on the closed ring nearest each point; every ring cut under the tab top needs one, and a point that cannot hold a tab is refused by name - no tab is moved or dropped");
        if let Some(why) = pick::refusal(&state.op_ui.params).or_else(|| on_sketch.then(|| SKETCH.to_owned())) {
            consequence(ui, &why);
        }
    });
}
