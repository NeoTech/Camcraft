//! The Issues rows of the fixtures of other setups that stand where a setup cuts (#10170,
//! `camcraft_app::fixture_elsewhere`): one question for each setup, and one button for a yes. The
//! Fixture row of the Checks tab reads the same questions, so it never says "passed" over one.
//!
//! The paths are read once for each change of the document (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`).
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex};

use camcraft_app::commands::ConfirmFixturesOff;
use camcraft_app::fixture_elsewhere::{self, Question};

use super::checks::{CheckRow, Verdict};
use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::{ErrorScope, State};

type Found = Arc<Vec<Question>>;

/// The one slot: the document, its revision, and its open questions.
#[derive(Default)]
pub(crate) struct OffRows {
    slot: Mutex<Option<(u64, u64, Found)>>,
}

pub(crate) fn found(state: &State) -> Found {
    let key = (state.history.identity(), state.doc_version);
    let read = || {
        let _span = crate::frame_cost::span("issues_off_rows");
        Arc::new(fixture_elsewhere::questions(&state.world).into_iter().filter(|q| !q.answered).collect::<Vec<_>>())
    };
    match state.checks_cache.off.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((id, docs, f)) if (*id, *docs) == key => Arc::clone(f),
            _ => {
                let f = read();
                *slot = Some((key.0, key.1, Arc::clone(&f)));
                f
            }
        },
        Err(_) => read(),
    }
}

/// One button for a yes. Where a yes covers none of the fixtures, it goes to the first one, to repair it.
fn fix_of(q: &Question) -> Fix {
    match (q.covered().next(), q.uncovered().next()) {
        (None, Some(unread)) => Fix::ShowFixture(unread.fixture.clone()),
        _ => Fix::FixturesOff(q.setup.clone().unwrap_or_default()),
    }
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let row = |q: &Question| IssueRow {
        level: Level::Failed,
        cause: q.text(),
        fix: fix_of(q),
        op: None,
        say: Say::stops(),
    };
    found(state).iter().map(row).collect()
}

/// The Fixture row: a pass did not read the fixtures of the other setups.
pub(crate) fn judged(state: &State, row: CheckRow) -> CheckRow {
    if row.verdict != Verdict::Passed && row.verdict != Verdict::Partial {
        return row;
    }
    match found(state).first() {
        Some(q) => CheckRow { verdict: Verdict::Failed, cause: q.text(), ..row },
        None => row,
    }
}

impl State {
    /// The "All are off" button: one `ConfirmFixturesOff`, one undo step.
    pub(crate) fn confirm_fixtures_off(&mut self, setup: &str) {
        match ConfirmFixturesOff::yes(&self.world, setup) {
            Ok(command) => {
                self.land_fixture_edit(command);
                *self.status = format!("{setup}: the fixtures of the other setups are off the machine");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("not confirmed: {err}")),
        }
    }
}
