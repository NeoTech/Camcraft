//! Share visible paths in program order. Provenance: CamCraft viewport
//! selection, operation and setup visibility rules, #2238.

use super::{Arc, Entity, State, lock};
use crate::play_inspect::Paths;
use camcraft_app::selection::Selection;

pub(super) struct Shown {
    revision: (u64, u64),
    selection: Selection,
    all: bool,
    hidden: Vec<String>,
    setups: Vec<String>,
    active: Option<String>,
    mode: Paths,
    current: Option<String>,
    paths: Arc<Vec<Entity>>,
    /// The key may draw before the scene. A paused key must not walk the
    /// moves again while there is no line cache for this operation yet.
    pub(super) kinds: Option<[bool; 3]>,
}

/// Follow the operation name, not elapsed time or a slot that can change
/// meaning when a script is replaced. A stale timeline cannot identify it.
#[derive(Clone, Copy)]
struct Filter<'a> {
    mode: Paths,
    current: Option<&'a str>,
}

impl<'a> Filter<'a> {
    fn of(state: &'a State) -> Self {
        let Some(sim) = &state.sim else { return Self { mode: Paths::Normal, current: None } };
        let mode = state.inspect.paths;
        let current = if matches!(mode, Paths::Current | Paths::Move)
            && let Some((version, script)) = &state.sim_script_cache
            && *version == state.doc_version
        {
            script.at(sim.t).op.and_then(|i| script.ops.get(i)).map(String::as_str)
        } else {
            None
        };
        Self { mode, current }
    }

    /// Current replaces selection and Show all. Both browser eyes and
    /// suppression remain authoritative in every mode.
    fn shows(self, state: &State, name: &str, entity: &Entity) -> bool {
        let wanted = match self.mode {
            Paths::Normal => state.show_all_paths || state.selection().is_selected(&state.world, entity),
            Paths::Current | Paths::Move => self.current == Some(name),
            Paths::Hidden => false,
        };
        wanted && !camcraft_app::active_program::is_suppressed(&state.world, entity)
            && !state.hidden_paths.iter().any(|h| h == name) && !state.op_hidden_by_setup(name)
    }
}

#[cfg(test)]
pub(crate) fn path_shown(state: &State, name: &str, entity: &Entity) -> bool {
    Filter::of(state).shows(state, name, entity)
}

pub(crate) fn shown_paths(state: &State) -> Arc<Vec<Entity>> {
    let revision = (state.history.revision().get(), camcraft_app::operation::path_display_revision(&state.world));
    let filter = Filter::of(state);
    // play_setup can move the setup cursor without a document edit.
    let active = camcraft_app::setup::stored_active(&state.world);
    let cache = &state.frame_cache.paths;
    if let Some(old) = &lock(cache).shown
        && old.revision == revision
        && old.mode == filter.mode
        && old.current.as_deref() == filter.current
        && old.active == active
        && (filter.mode != Paths::Normal || (old.selection == *state.selection() && old.all == state.show_all_paths))
        && old.hidden == state.hidden_paths
        && old.setups == state.shown_setups
    {
        return Arc::clone(&old.paths);
    }
    let _span = crate::frame_cost::span("view/paths.build");
    let paths = Arc::new(if filter.mode == Paths::Hidden {
        Vec::new()
    } else {
        camcraft_app::setup::operation_order(&state.world)
            .into_iter().filter(|(name, e)| filter.shows(state, name, e)).map(|(_, e)| e).collect()
    });
    lock(cache).shown = Some(Shown {
        revision,
        selection: state.selection().clone(),
        all: state.show_all_paths,
        hidden: state.hidden_paths.clone(),
        setups: state.shown_setups.clone(),
        active,
        mode: filter.mode,
        current: filter.current.map(str::to_owned),
        paths: Arc::clone(&paths),
        kinds: None,
    });
    paths
}

/// Program availability includes hidden paths, and leaves out suppressed
/// operations. Its inputs are independent of the browser eyes and the
/// selection; to suppress is a command, so the revision moves with it.
pub(crate) fn has_paths(state: &State) -> bool {
    use camcraft_app::model;
    let revision = (state.history.revision().get(), camcraft_app::operation::path_display_revision(&state.world));
    let cache = &state.frame_cache.paths;
    if let Some((was, answer)) = lock(cache).has_paths && was == revision {
        return answer;
    }
    let _span = crate::frame_cost::span("view/has_paths.build");
    let any = model::named_entities(&state.world).into_iter()
        .filter(|(_, e)| model::is_operation(&state.world, e))
        .any(|(_, e)| !camcraft_app::active_program::is_suppressed(&state.world, &e) && model::has_toolpath(&state.world, &e));
    lock(cache).has_paths = Some((revision, any));
    any
}

#[cfg(test)]
#[path = "shown_paths_tests.rs"]
mod tests;
