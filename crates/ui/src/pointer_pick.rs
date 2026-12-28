//! The pointer over the 3D view: the light under the mouse and the click go
//! through one routine, so a thing lights only when a click takes it.
//! Provenance: our own pick law over our own pick API.

use camcraft_app::commands::PageEdit;
use camcraft_app::operation::{self, AreaControls, GeoSel};
use camcraft_app::{model, pick};

use super::{Mods, feature_routed, inside_viewport, op_pick_locked, ray_at};
use crate::pick_collectors::current;
use crate::state::{BoundaryPick, CommandKind, GeoPick, HoverHit, State};

/// A light that is no face, edge or corner of a model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark {
    Point([f64; 3]),
    Axis([f32; 2], [f32; 2]),
}

/// What the light under the mouse keeps from frame to frame. View state only.
#[derive(Default)]
pub(crate) struct Preview {
    pub mark: Option<Mark>,
    memo: Option<(Key, Option<Light>)>,
    /// How many times a check ran: a mouse that rests asks once.
    #[cfg(test)]
    pub builds: usize,
}

#[derive(Clone)]
pub(crate) enum Light {
    Feature(HoverHit),
    Point([f64; 3]),
}

/// What a check read beside the document.
#[derive(PartialEq)]
pub(crate) enum Probe {
    /// A pick, the facet under the mouse, whether it adds or removes, and the
    /// edits of the open page that go into the document first.
    Geometry(GeoSel, usize, bool, Option<Box<PageEdit>>),
    /// The same for an armed boundary row, over the draft of the page.
    Boundary(GeoSel, usize, bool, BoundaryPick, Box<AreaControls>),
    /// A pick, the facet, and what the check reads of its draft.
    Draft(GeoSel, usize, String),
    /// A hit on a body, the place of it, and the light.
    Hole(String, [f64; 3], HoverHit),
    /// A place on the sheet, its height and the reach.
    Sheet([f64; 2], f64, f64),
}

impl Probe {
    pub(crate) fn operation(state: &State, pick: &GeoSel, facet: usize, toggle: bool) -> Self {
        match state.boundary_pick {
            Some(row) => Self::Boundary(pick.clone(), facet, toggle, row, Box::new(state.op_ui.area.clone())),
            None => Self::Geometry(pick.clone(), facet, toggle, state.waiting_page_edit().map(Box::new)),
        }
    }
}

#[derive(PartialEq)]
struct Key {
    revision: [u64; 5],
    setup: Option<String>,
    operation: String,
    input: Probe,
}

/// Light what `check` gives, and keep the answer while nothing that it read
/// changes. The click never reads the kept answer: it runs its own check.
pub(crate) fn cached(state: &mut State, input: Probe, check: impl FnOnce(&State) -> Option<Light>) {
    let key = Key {
        revision: [
            state.history.revision().get(),
            state.doc_version,
            operation::display_revision(&state.world),
            model::geometry_revision(),
            model::model_revision(),
        ],
        setup: camcraft_app::setup::active(&state.world),
        operation: state.op_ui.name.clone(),
        input,
    };
    let light = if let Some((old, light)) = &state.pick_preview.memo
        && *old == key
    {
        light.clone()
    } else {
        let _span = crate::frame_cost::span("ui/viewport.pick_preview");
        #[cfg(test)]
        {
            state.pick_preview.builds += 1;
        }
        let light = check(state);
        state.pick_preview.memo = Some((key, light.clone()));
        light
    };
    match light {
        Some(Light::Feature(hit)) => state.hover = Some(hit),
        Some(Light::Point(at)) => state.pick_preview.mark = Some(Mark::Point(at)),
        None => {}
    }
}

/// Does a click in the view pick something now? A pick of the page or of a
/// setup draft, or the Face, Edge or Vertex mode of an open operation.
pub(crate) fn pick_armed(state: &State) -> bool {
    state.look_at_armed
        || state.look_at_plane_armed
        || current(state).is_some()
        || (!state.op_ui.name.is_empty() && state.geo_pick != GeoPick::Model && !op_pick_locked(state))
}

/// Esc on a pick that no operation page stops. `false` when nothing was armed.
pub(crate) fn stop_armed_pick(state: &mut State) -> bool {
    if !pick_armed(state) {
        return false;
    }
    if state.look_at_armed || state.look_at_plane_armed {
        crate::look_at::arm(state, false);
    } else {
        if let Some(pick) = current(state) {
            pick.stop(state);
        }
        state.geo_pick = GeoPick::Model;
        *state.status = "Stopped picking".into();
    }
    state.clear_pick_highlight();
    true
}

#[cfg(test)]
pub(crate) fn update_hover(state: &mut State, p: [f32; 2], held: bool) {
    update_hover_with_mods(state, p, held, Mods::default());
}

/// Light what a click at `p` takes, with the keys that are held. Nothing lights
/// while a button is held, off the image, or while the simulation shows
/// another setup than the active one: a click takes nothing there.
pub(crate) fn update_hover_with_mods(state: &mut State, p: [f32; 2], held: bool, mods: Mods) {
    let free = state.drag.is_none() && !held && state.viewport_hot && inside_viewport(state, p);
    if free && !state.play_elsewhere && !crate::pick_home::left(state) {
        visit(state, p, Mods { double: false, ..mods }, false);
    } else {
        state.clear_pick_highlight();
    }
}

/// A click in the view at `p`.
pub(crate) fn pick_at(state: &mut State, p: [f32; 2], mods: Mods) {
    crate::pick_home::end_left(state);
    visit(state, p, mods, true);
}

/// The one way of the pointer into the view. It lights what a click takes, and
/// with `click` it takes it.
fn visit(state: &mut State, p: [f32; 2], mods: Mods, click: bool) {
    state.clear_pick_highlight();
    if state.look_at_plane_armed {
        state.pick_preview.mark = crate::look_at_plane::pick(state, p).map(|m| Mark::Axis(m.from, m.to));
        if click {
            crate::look_at_plane::click(state, p);
        }
        return;
    }
    if state.look_at_armed {
        state.hover = crate::look_at::hit(state, p).map(|(_, hit)| hit);
        if click {
            crate::look_at::click(state, p);
        }
        return;
    }
    // The WCS page's picks win over entity picking while armed: a marker (a
    // click beside one still picks normally) and the #739 circle centre.
    if crate::wcs_circle_pick::visit(state, p, click).is_some() {
        return;
    }
    // #1514: off the Geometry tab the click is swallowed whole - no geometry
    // change, and no model select that would swap the dialog.
    if op_pick_locked(state) {
        if click {
            *state.status = "picking is off - open the Geometry tab to change the selection".into();
        }
        return;
    }
    // #692: every feature click resolves through the one pick rule.
    if feature_routed(state) {
        crate::feature_click::visit(state, p, mods, click);
        return;
    }
    let Some((origin, dir)) = ray_at(state, p) else { return };
    // A hidden model is transparent to the ray: a click selects what the user
    // sees. A stock hit is read against the machined mesh when one is drawn.
    let hit = pick::first_hit_f(&state.world, origin, dir, |name| state.hidden_in_view(name));
    let (hit, facet) = crate::machined::filter_hit_facet(state, origin, dir, hit);
    state.hover_mesh = facet;
    state.hover = hit.map(|(entity, facet, _)| HoverHit { entity, facet, feature: None });
    if click {
        let hit = state.hover.as_ref().map(|h| h.entity.clone());
        state.remember_selection_for_undo(hit.as_deref());
        // Status is the feedback channel: a pick always says what it did.
        *state.status = hit.as_ref().map_or_else(|| "no model under the cursor".into(), |name| format!("selected {name}"));
        state.pending.push_back(CommandKind::Select(hit));
    }
}
