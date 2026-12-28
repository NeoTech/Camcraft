//! Esc for the 3D view, after the operation page had its say: a pick that no
//! operation page stops (the setup page, Look at), then the view tool.
//! Provenance: our own page law; no vendor material.

use egui::{Context, Id, Key, Modifiers};

use crate::egui_app::{kit_window, viewport_bar};
use crate::op_draft::NextEsc;
use crate::pick_collectors::{Collector, current};
use crate::state::State;

fn focus_id() -> Id {
    Id::unique("view-esc-focus")
}

/// Which control has the keys at the end of a frame: egui takes the focus away
/// before the next frame sees the Esc, and a field keeps its own Esc.
pub(in crate::egui_app) fn note(ctx: &Context) {
    let focused = ctx.memory(|m| m.focused().is_some());
    ctx.data_mut(|d| d.insert_temp(focus_id(), focused));
}

/// Nothing over the view has its own use for the key.
fn free(ctx: &Context, state: &State) -> bool {
    !ctx.data(|d| d.get_temp::<bool>(focus_id())).unwrap_or(false)
        && !kit_window::any_open(ctx)
        && state.body_drag.is_none()
        && state.body_turn.is_none()
        && crate::model_align_pick::live(state).is_none()
        && !crate::measure_pick::collecting(state)
}

/// Is a pick armed that the operation page does not stop?
fn setup_pick(state: &State) -> bool {
    let page = [Collector::StartExit, Collector::HolePick, Collector::SheetTabs, Collector::Boundary];
    state.look_at_armed || state.look_at_plane_armed || current(state).is_some_and(|pick| !page.contains(&pick))
}

/// Does Esc stop the pick of a setup page or a Look at? The line over the view
/// names the key only where it works.
pub(in crate::egui_app) fn stops_setup_pick(ctx: &Context, state: &State) -> bool {
    setup_pick(state) && free(ctx, state)
}

/// Before the panes draw. `esc` is what the operation page does with the key;
/// it comes back when the view has no use for it.
pub(in crate::egui_app) fn before(ctx: &Context, state: &mut State, press: &mut Option<[f32; 2]>, esc: Option<NextEsc>) -> Option<NextEsc> {
    let next = esc?;
    if next == NextEsc::Field || !free(ctx, state) {
        return esc;
    }
    let over_view = state.viewport_hot || press.is_some() || state.drag.is_some();
    let page_stops = next == NextEsc::Pick && state.op_page.drawn_last;
    let done = if setup_pick(state) {
        crate::interact::stop_armed_pick(state)
    } else {
        !page_stops && over_view && viewport_bar::stop_tool(state)
    };
    if !done {
        return esc;
    }
    *press = None;
    state.drag = None;
    state.pick_box = None;
    ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    ctx.request_repaint();
    None
}
