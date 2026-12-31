//! Isolate one timed motion on the workpiece while the map keeps the whole pass.
//! Provenance: CamCraft's Script, program coordinates, work turns and move colours.
//! Only feed and rapid survive on this tape. The program's own Issues list still
//! owns warnings, with no guesses about which segment produced a finding.

use super::{Paths, map};
use crate::path_overlay::PathOverlay;
use crate::state::State;
use crate::work_turn::{self, TurnView};
use camcraft_app::cl::MoveKind;
use camcraft_app::sim::{Readout, Script};
use std::sync::{Arc, Mutex, Weak};

type Lines = Arc<Vec<[f32; 6]>>;

struct Entry {
    source: Weak<Script>,
    index: usize,
    ink: [f32; 3],
    turn: [u64; 8],
    lines: Lines,
}

#[derive(Default)]
pub(crate) struct Cache(Mutex<Option<Entry>>);

pub(crate) fn selected(state: &State) -> bool {
    state.sim.is_some() && state.inspect.paths == Paths::Move
}

pub(crate) fn kinds(state: &State) -> Vec<MoveKind> {
    visible(state).map(|(kind, _)| kind).into_iter().collect()
}

pub(crate) fn overlay(state: &State) -> PathOverlay {
    let mut out = PathOverlay::default();
    if let Some((_, lines)) = visible(state) {
        out.lines.share(&lines, lines.len());
    }
    out
}

fn visible(state: &State) -> Option<(MoveKind, Lines)> {
    let t = state.sim.as_ref()?.t;
    let (sc, view) = if let Some(play) = &state.nc.play {
        // The NC reader has already mapped program coordinates into the
        // world. Neither the nose offset nor the chuck changes the path.
        if !play.scene.visible || play.pinned_off_move(t) {
            return None;
        }
        (&play.script, None)
    } else {
        let (version, script) = state.sim_script_cache.as_ref()?;
        if *version != state.doc_version || crate::path_overlay::shown_paths(state).is_empty() {
            return None;
        }
        (script, work_turn::play_view(state))
    };
    let palette = crate::egui_app::colorvision::palette_of(&state.session_prefs);
    state.inspect.active.get(sc, t, view, |kind| crate::path_lines::move_colour(palette, kind, false, 1.0))
}

impl Cache {
    fn get(
        &self,
        sc: &Arc<Script>,
        t: f64,
        view: Option<TurnView>,
        colour: impl FnOnce(MoveKind) -> [f32; 3],
    ) -> Option<(MoveKind, Lines)> {
        let index = map::index(sc, t)?;
        // A dwell can share a segment and a line number with travel.
        // Recheck it even if this frame would otherwise hit the cache.
        let s = &sc.segs[index];
        if s.pl <= 0. || matches!(sc.at(t).readout, Readout::Dwell(_)) {
            return None;
        }
        let kind = if s.feed.is_some() { MoveKind::Feed } else { MoveKind::Rapid };
        let ink = colour(kind);
        // Use the viewport's pixel-space dash flag on every rapid leg,
        // including retracts and connectors. Feed chords stay continuous.
        let ink = if kind == MoveKind::Rapid { crate::viewport::dashed(ink) } else { ink };
        let turn = view.map_or(work_turn::NO_TURN, |v| v.bits);
        let mut cache = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(old) = cache.as_ref()
            && old.source.ptr_eq(&Arc::downgrade(sc))
            && old.index == index
            && old.ink == ink
            && old.turn == turn
        {
            return (!old.lines.is_empty()).then(|| (kind, Arc::clone(&old.lines)));
        }
        let _span = crate::frame_cost::span("view/active_move.build");
        let mut lines = draw(sc, index, ink).unwrap_or_default();
        work_turn::turn_lines(&mut lines, view.as_ref());
        let lines = Arc::new(lines);
        *cache = Some(Entry { source: Arc::downgrade(sc), index, ink, turn, lines: Arc::clone(&lines) });
        (!lines.is_empty()).then_some((kind, lines))
    }
}

fn draw(sc: &Script, index: usize, ink: [f32; 3]) -> Option<Vec<[f32; 6]>> {
    let mut walk = Vec::new();
    map::append_move(sc, index, &mut walk)?;
    let mut lines = Vec::with_capacity(walk.len() * 2);
    for leg in walk {
        if leg.from != leg.to {
            crate::interact::push_line(&mut lines, leg.from, leg.to, ink);
        }
    }
    lines.iter().flatten().all(|x| x.is_finite()).then_some(lines)
}

#[cfg(test)]
#[path = "active/tests.rs"]
mod tests;
