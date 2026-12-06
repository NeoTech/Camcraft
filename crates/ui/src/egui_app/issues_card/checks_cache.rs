//! The Checks rows' cache (#5504, review of #5700; the #2238 frame-cost
//! rule in `crates/ui/AGENTS.md`). The machine's limit check walks every
//! move, so the rows are computed only when their inputs change. The key
//! is the inputs themselves, read cheaply each frame: for each operation
//! its name, state word, stored generation stamp and warning counts, and
//! for each setup its machine. `State` owns the cache (never a widget),
//! and the key, not `doc_version`, decides when it is stale. The post gate
//! never reads it.
//! Provenance: our own code; no HSMWorks material.

use camcraft_app::operation::GenStamp;
use camcraft_app::{model, program_entry, setup, setup_mount};

use super::checks::{self, CheckRow};
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// Everything the Checks rows read.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    ops: Vec<(String, Word, Option<GenStamp>, usize, usize)>,
    machines: Vec<(String, Option<camcraft_app::machine::Machine>)>,
}

impl Key {
    fn of(state: &State) -> Self {
        let w = &state.world;
        let ops = program_entry::sequence(w)
            .into_iter()
            .filter(|(_, e)| model::is_operation(w, e) && !program_entry::is_entry(w, e))
            .map(|(name, e)| {
                let st = OperationState::of(w, &e);
                let stamp = model::operation_of(w, &e).and_then(|o| o.stamp);
                (name, st.word, stamp, st.warnings, st.refusing)
            })
            .collect();
        let names = setup::names(w);
        let ctxs: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
        let machines = ctxs.into_iter().map(|ctx| setup_mount::machine_of(w, ctx)).collect();
        Self { ops, machines }
    }
}

/// The cached rows and the inputs they were computed from.
#[derive(Default)]
pub(crate) struct ChecksCache {
    key: Option<Key>,
    rows: Vec<CheckRow>,
    /// How many times the rows were computed (the counter test reads it).
    #[cfg_attr(not(test), allow(dead_code))]
    computed: usize,
}

impl ChecksCache {
    /// How many times the rows were computed.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> usize {
        self.computed
    }
}

impl State {
    /// The Checks rows: from the cache while their inputs are unchanged.
    pub(crate) fn check_rows(&mut self) -> Vec<CheckRow> {
        let key = Key::of(self);
        if self.checks_cache.key.as_ref() != Some(&key) {
            let _span = crate::frame_cost::span("issues_checks");
            self.checks_cache.rows = checks::collect(self);
            self.checks_cache.key = Some(key);
            self.checks_cache.computed += 1;
        }
        self.checks_cache.rows.clone()
    }
}
