//! With an operation selected or open, the fixtures (the vise, the
//! parallels) are drawn faded - translucent, in the stock pass - so the
//! stock can be seen through them from the Front
//! and Isometric views (flow walk 4: the vise body was an opaque grey wall).
//! Only a fixture that the up-to-date toolpath of that operation was found
//! clear of fades (`camcraft_app::fixture_clear`): a fixture that was added or
//! moved after the last Generate, a path that is out of date, and an
//! operation that was never generated leave every fixture solid, as before.
//! A fixture an operation strikes keeps its opaque warning colour, and so does
//! a fixture that is selected (its selection colour). A faded fixture keeps its
//! edges in every display mode. Display only: no document change, picking and
//! the posted program read nothing here.
//! Provenance: our own design notes (flow v2 4.3).

use std::sync::Arc;

use camcraft_app::model;

use crate::shade_cache::ModelSrc;
use crate::state::{State, UiTarget};
use crate::viewport::GpuPart;

/// The vertex class of a faded fixture: read by `fs_stock` (translucent
/// cool grey) and, like the incoming stock, drawn after the stock.
pub(crate) const FADED_CLASS: f32 = 5.0;

/// The operation that the view follows: the playing one of a job with more
/// setups, the open page's, else the selected one.
fn operation(state: &State) -> Option<String> {
    if let Some((op, _)) = crate::play_setup::playing(state) {
        return Some(op);
    }
    match state.pane_target() {
        UiTarget::Operation(name) => Some(name),
        _ => state.selected_operation(),
    }
}

type Sources = Vec<(usize, Arc<Vec<[f32; 3]>>)>;

/// `collect_parts`' result with the fixtures faded while an operation is
/// selected or open. A faded body leaves the shadow and occlusion bodies
/// (it is no longer an opaque model part), so their vertex order still lines up.
pub(crate) fn faded(state: &State, (mut parts, mut bodies, sources): (Vec<GpuPart>, Vec<ModelSrc>, Sources)) -> (Vec<GpuPart>, Vec<ModelSrc>, Sources) {
    let Some(op) = operation(state) else {
        return (parts, bodies, sources);
    };
    // One question for the strike colour and the fade: a fixture that the
    // selected operation or the followed one strikes stays solid.
    let mut struck = state.fixture_highlight();
    struck.extend(state.struck_by(&op).map(|s| s.fixtures).unwrap_or_default());
    let clear = state.fixtures_clear_of(&op);
    let shown = model::model_entities(&state.world).into_iter().filter(|(name, _)| !state.hidden_in_view(name));
    for (at, (name, entity)) in shown.enumerate() {
        if !model::is_fixture(&state.world, &entity) || struck.contains(&name) || !clear.contains(&name) {
            continue;
        }
        let Some(part) = parts.get_mut(at).filter(|p| !p.stock && !p.selected && !p.verts.is_empty()) else { continue };
        part.stock = true;
        part.classes = vec![FADED_CLASS; part.verts.len()];
        if let Some((_, verts)) = sources.iter().find(|(i, _)| *i == at) {
            bodies.retain(|b| !Arc::ptr_eq(&b.verts, verts));
        }
    }
    (parts, bodies, sources)
}

#[cfg(test)]
#[path = "fixture_fade_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "fixture_fade_clear_tests.rs"]
mod clear_tests;
