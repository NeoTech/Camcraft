//! The setup of an Issues row. With more than one setup the second line of a row
//! starts with its setup, and the rows of one rank stand in the order of the setups.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::setup;

use super::rows::{Fix, IssueRow};
use crate::state::State;

/// The setup that the row is about: the one of its operation, or the one that its
/// fix opens. `None` for a row of the document (an import, the post).
fn of(state: &State, row: &IssueRow) -> Option<String> {
    if let Some(op) = row.operation() {
        return state.setup_of(op);
    }
    match &row.fix {
        Fix::ChooseMachine(s) | Fix::ChoosePost(s) | Fix::ChooseOffset(s) | Fix::SetSeparation(s) | Fix::ShowStockSource(s)
        | Fix::CheckStock(s) | Fix::SetWorkZero(s) | Fix::KeepModelOrigin(s) => Some(s.clone()),
        // The button names the setup to generate; the row is about the one that takes its
        // stock, which its title names first.
        Fix::RegenerateSetup(_) => setup::names(&state.world).into_iter().find(|n| row.title().strip_prefix(n.as_str()).is_some_and(|rest| rest.starts_with(':'))),
        Fix::Reselect(op) => state.setup_of(op),
        _ => None,
    }
}

/// Whether the title has the name `name` as a word of its own.
fn names(title: &str, name: &str) -> bool {
    title.match_indices(name).any(|(at, _)| {
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        edge(title.get(..at).and_then(|s| s.chars().next_back())) && edge(title.get(at + name.len()..).and_then(|s| s.chars().next()))
    })
}

/// Name the setup of each row and put the rows of one rank in the order of the
/// setups; a row of the document stands before them. One setup needs no name, and a
/// title that names the setup says it once.
pub(super) fn name_and_order(state: &State, rows: &mut [IssueRow]) {
    let order = setup::names(&state.world);
    if order.len() < 2 {
        return rows.sort_by_key(IssueRow::rank);
    }
    let place = |row: &IssueRow| of(state, row).and_then(|s| order.iter().position(|n| *n == s));
    rows.sort_by_cached_key(|row| (row.rank(), place(row).map_or(0, |i| i.saturating_add(1))));
    for row in rows {
        row.say.setup = place(row).and_then(|i| order.get(i)).filter(|s| !names(row.title(), s)).cloned();
    }
}
