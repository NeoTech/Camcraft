//! What a click on a feature takes, for each pick that can be armed. One
//! routine serves the light under the mouse and the click: it finds the owner
//! of the pick, asks the owner's own check, and on a click runs the owner's
//! `take`, which asks the same check and says why it refuses.
//! Provenance: our own routing over our own pick API.

use camcraft_app::commands::SetOperationGeometry;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::pick::{FeaturePick, PickTarget};

use super::{Ask, hover_of, named_or_body_only, operation_pick};
use crate::boundary_draft::PickMods;
use crate::interact::{Light, Mods, Probe, cached};
use crate::pick_collectors::{Collector as C, current};
use crate::state::State;

type Check = fn(&State, &GeoSel) -> Result<(), String>;
type Take = fn(&mut State, GeoSel);

/// The check and the receiver of a pick that takes one feature for each click.
fn receiver(owner: C) -> Option<(Check, Take)> {
    Some(match owner {
        C::Measure => (|s, g| camcraft_app::pick::measure::read(&s.world, g).map(|_| ()), crate::measure_pick::take),
        C::Locate => (crate::locate_pick::accepts, crate::locate_pick::take),
        C::WireSync => (|s, g| crate::wire_sync_pick::point(s, g).map(|_| ()), crate::wire_sync_pick::take),
        C::Points => (crate::points_pick::accepts, crate::points_pick::take),
        C::Wcs => (|_, _| Ok(()), crate::wcs_pick::take),
        C::Axis => (crate::axis_pick::accepts, crate::axis_pick::take),
        C::Plane => (crate::plane_pick::accepts, crate::plane_pick::take),
        C::Cylinder => (crate::cylinder_pick::accepts, crate::cylinder_pick::take),
        C::ModelAlign => (crate::model_align_pick::accepts, crate::model_align_pick::take),
        C::TiltFace => (|s, g| crate::tilt_face_pick::solve(s, g).map(|_| ()), crate::tilt_face_pick::take),
        C::Origin => (crate::origin_pick::accepts, crate::origin_pick::take),
        // The operation's own geometry, and the picks that read a place.
        C::Boundary | C::WcsAnchor | C::WcsCircle | C::StartExit | C::Text | C::HolePick | C::SheetTabs => return None,
    })
}

/// What a check that measures the model reads of its draft: the answer is kept
/// while this and the document stay the same. `None` for a check that costs
/// nothing.
fn draft_read(state: &State) -> Option<String> {
    Some(match current(state)? {
        owner @ C::Measure => format!("{owner:?}"),
        owner @ C::ModelAlign => format!("{owner:?} {:?}", crate::model_align_pick::live(state).map(|d| &d.model)),
        owner @ C::TiltFace => format!("{owner:?} {}", state.op_ui.params.tilt().is_some()),
        owner @ C::Points => format!("{owner:?} {:?}", state.points_pick.as_ref().map(|d| (&d.setup, d.picks.len()))),
        owner @ C::Axis => format!("{owner:?} {:?}", state.axis_pick.as_ref().and_then(|d| Some((&d.setup, d.by(d.picking?))))),
        _ => return None,
    })
}

/// Light what a click on `found` takes, or take it. A refused click still goes
/// to the receiver, which says why.
pub(super) fn route(state: &mut State, found: &FeaturePick, sel: Option<FeatureSel>, ask: Ask, mods: Mods, click: bool) {
    let owner = current(state);
    let hit = hover_of(found, sel.clone());
    match owner {
        Some(C::HolePick) => {
            // Asked before the click: the click changes the list that it asks.
            if crate::hole_pick::page_stored(state) {
                let probe = Probe::Hole(found.entity.clone(), found.at, hit.clone());
                cached(state, probe, |s| crate::hole_pick::prepare(s, found).is_ok().then_some(Light::Feature(hit)));
            }
            if click {
                crate::hole_pick::take(state, found);
            }
            return;
        }
        Some(C::StartExit) => {
            let role = state.op_ui.start_exit_pick;
            state.hover = role.and_then(|role| crate::start_exit_pick::point(state, found, role).ok()).map(|_| hit);
            if click {
                crate::start_exit_pick::take(state, found);
            }
            return;
        }
        Some(C::Text) => {
            state.hover = state.text_pick_point(found.at).map(|_| hit);
            if click {
                state.take_text_pick(found.at);
            }
            return;
        }
        _ => {}
    }
    let named = if click { named_or_body_only(state, &found.entity, sel, ask.noun()) } else { sel };
    let Some(feature) = named else { return };
    let pick = GeoSel { entity: found.entity.clone(), feature };
    if let Some((check, take)) = owner.and_then(receiver) {
        let light = |s: &State| check(s, &pick).is_ok().then_some(Light::Feature(hit.clone()));
        match draft_read(state) {
            Some(draft) => cached(state, Probe::Draft(pick.clone(), hit.facet, draft), light),
            None => state.hover = check(state, &pick).is_ok().then_some(hit),
        }
        if click {
            take(state, pick);
        }
        return;
    }
    if !crate::axis_pick::stray(state) {
        let toggle = mods.command || mods.shift;
        let probe = Probe::operation(state, &pick, hit.facet, toggle);
        cached(state, probe, |s| operation_takes(s, &found.target, &pick, toggle).then_some(Light::Feature(hit)));
    }
    if click {
        operation_pick(state, &found.target, pick, mods);
    }
}

/// Does a click change the open operation: its geometry, or the boundary row
/// that is armed? The command itself answers for the geometry.
fn operation_takes(state: &State, target: &PickTarget, pick: &GeoSel, toggle: bool) -> bool {
    let name = state.picked_operation();
    if name.is_empty() {
        return false;
    }
    if let Some(row) = state.boundary_pick {
        return !matches!(target, PickTarget::Point(_))
            && crate::boundary_draft::accepts(state, row, pick, PickMods { toggle, close: false });
    }
    state.page_edits_land()
        && crate::geo_pick_toggle::list_edit(state, &name, pick, toggle).is_ok_and(|edit| {
            // The last pick that goes out gives the whole stock back.
            (edit.removed && edit.items.is_empty()) || SetOperationGeometry::new(&state.world, &name, edit.items).is_ok()
        })
}
