//! What a click on a face or an edge leaves in the lists of the Boundary group,
//! or why it leaves nothing. The click and the light under the mouse both ask
//! here; nothing is written.
//! Provenance: our own UI law; no vendor material consulted.

use camcraft_app::model;
use camcraft_app::operation::{self, BoundaryShape, GeoSel};

use super::PickMods;
use crate::state::{BoundaryPick, State};

/// The list of an entry after a click on `pick`, and the word for it, or why
/// the click takes nothing.
pub(super) fn next_picks(state: &State, current: Vec<GeoSel>, pick: &GeoSel, mods: PickMods) -> Result<(Vec<GeoSel>, &'static str), String> {
    if mods.close {
        let with: Vec<GeoSel> = if current.contains(pick) { current } else { [current, vec![pick.clone()]].concat() };
        return Ok(match operation::extend_to_loop(&state.world, &with) {
            Ok(c) => (c, "closed around its loop"),
            Err(_) => (with, "added (no face loop runs through these edges, so it stays open)"),
        });
    }
    if !mods.toggle {
        return Ok((vec![pick.clone()], "picked"));
    }
    // #5890: a face and the tangent band that holds it never sit together.
    let face_pick = matches!(pick.feature, operation::FeatureSel::Face(_) | operation::FeatureSel::Patch(_));
    if face_pick && !current.contains(pick) {
        return match crate::pick_overlap::fold(&state.world, current, pick) {
            Ok(n) => Ok((n, "added")),
            Err(why) => Err(format!("{} {why}", camcraft_app::pick::geo_label(&state.world, pick))),
        };
    }
    let (n, removed) = operation::toggle_run(&state.world, &current, pick);
    Ok((n, if removed { "removed" } else { "added" }))
}

/// Does a click on `pick` change the draft of `target`? The light under the
/// mouse asks the same steps as [`super::take_pick`].
pub(crate) fn accepts(state: &State, target: BoundaryPick, pick: &GeoSel, mods: PickMods) -> bool {
    let area = &state.op_ui.area;
    let current = match target {
        BoundaryPick::DoNotTouch => return next_protected(state, pick, mods).is_ok(),
        BoundaryPick::Include | BoundaryPick::Exclude => Vec::new(),
        BoundaryPick::Open => area.open.as_ref().map(|o| o.picks.clone()).unwrap_or_default(),
        BoundaryPick::Extra(i) => match area.extra.get(i).map(|b| &b.shape) {
            Some(BoundaryShape::Picks(p)) => p.clone(),
            _ => return false,
        },
    };
    next_picks(state, current, pick, mods).is_ok()
}

/// The protected list after a click on `pick`, and the word for it, or why the
/// click takes nothing.
pub(super) fn next_protected(state: &State, pick: &GeoSel, mods: PickMods) -> Result<(Vec<GeoSel>, &'static str), String> {
    if matches!(pick.feature, operation::FeatureSel::Vertex(_)) {
        return Err(format!("{} of '{}' is a point - 'Do not touch' accepts faces or edges", pick.feature, pick.entity));
    }
    let src = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .map(|op| op.src);
    let area = &state.op_ui.area;
    if let Some(why) = operation::avoid_overlap_issue(&state.world, std::slice::from_ref(pick), src.as_ref(), area) {
        return Err(why);
    }
    let mut picks = area.do_not_touch.picks.clone();
    if let Some(pos) = picks.iter().position(|g| g == pick) {
        if !mods.toggle {
            return Err(format!("{} of '{}' is already protected in Do not touch", pick.feature, pick.entity));
        }
        picks.remove(pos);
        return Ok((picks, "removed from"));
    }
    // #5890: a face and the tangent band that holds it never sit together.
    crate::pick_overlap::fold(&state.world, picks, pick)
        .map(|items| (items, "added to"))
        .map_err(|why| format!("{} of '{}' {why} in Do not touch", pick.feature, pick.entity))
}
