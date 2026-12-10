//! The Classic Cut 2S separation requirement before the post step (#6384). When that post is chosen
//! and the job lacks the separation cut length that the post refuses without, the Post pane shows a
//! state word and this row holds the reason, with a link to the setting. The limit is
//! `camcraft_post::agie::separation`, read through `posting::agie::separation_gap`: the same
//! function the export refuses with. The gap is computed once per edit revision (the #2201 per-frame
//! rule in `crates/ui/AGENTS.md`): the slot holds the current revision only, `doc_version` only
//! grows, so opening a document replaces it at the next read. Every input (the post, its script
//! options, the operations) changes through a document command, which moves the revision.
//! Provenance: our own code; no HSMWorks material.

use std::sync::{Arc, Mutex};

use camcraft_app::posting::agie::separation_gap;

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The gap of one edit revision.
#[derive(Default)]
pub(crate) struct SeparationReason {
    slot: Mutex<Option<(u64, Option<Arc<IssueRow>>)>>,
    /// How many times the gap was computed (the counter test reads it).
    #[cfg(test)]
    built: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl SeparationReason {
    pub(crate) fn built(&self) -> usize {
        self.built.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// How many gaps the slot holds: 0 or 1 (the leak test reads it).
    pub(crate) fn len(&self) -> usize {
        self.slot.lock().ok().and_then(|s| s.as_ref().and_then(|(_, g)| g.as_ref().map(|_| 1))).unwrap_or(0)
    }
}

/// The row now (the gap's), from the slot while the revision is unchanged.
pub(crate) fn gap(state: &State) -> Option<Arc<IssueRow>> {
    let cache = &state.checks_cache.separation;
    let mut slot = cache.slot.lock().ok()?;
    if let Some((v, g)) = slot.as_ref()
        && *v == state.doc_version
    {
        return g.clone();
    }
    let _span = crate::frame_cost::span("issues_separation");
    #[cfg(test)]
    cache.built.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let g = separation_gap(&state.world).map(|g| {
        Arc::new(IssueRow {
            level: Level::Note,
            cause: format!("The Agie Wire EDM post will refuse this job. {}", g.cause),
            fix: Fix::SetSeparation(g.setup),
        })
    });
    *slot = Some((state.doc_version, g.clone()));
    g
}

/// Add the row, when the chosen post would refuse the job for its separation.
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    out.extend(gap(state).map(|row| (*row).clone()));
}

/// The Post pane's name row: the post's label, and the state word beside it while the chosen post
/// would refuse the job for its separation. The reason is the Issues row, not this pane.
pub(crate) fn post_row(ui: &mut egui::Ui, state: &State) {
    ui.label(camcraft_app::posting::post_label(&state.world));
    if gap(state).is_some() {
        let warn = crate::egui_app::colorvision::text_inks(ui, &state.world).warn;
        ui.label(egui::RichText::new(NEEDS_SEPARATION).color(warn));
    }
}

/// The state word of the Post pane.
pub(crate) const NEEDS_SEPARATION: &str = "Needs separation";
