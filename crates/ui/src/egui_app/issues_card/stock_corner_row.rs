//! #8438: a stored work zero that sits off the material an earlier setup left, or that
//! was set on a point of that material which is somewhere else now.
//! Provenance: our own Issues row. No vendor material.

use camcraft_app::setup;

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::State;

pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    for name in setup::names(&state.world) {
        let Some(cause) = crate::stock_corner_cache::off_line(state, &name) else {
            continue;
        };
        let moved = cause.contains(camcraft_app::wcs_left_point::CHECK);
        let (fix, facts) = if moved { (Fix::SetWorkZero(name), "the program still counts from the zero that you set") } else { (Fix::ChooseOffset(name), "") };
        let say = Say { facts: facts.to_owned(), ..Say::default() };
        out.push(IssueRow { level: Level::Review, cause, fix, op: None, say });
    }
}

/// Tests: does the Work zero group of the setup page have a tick for `setup`?
#[cfg(test)]
pub(crate) fn ticked(state: &State, setup: &str) -> bool {
    use crate::egui_app::{op_page::groups::Check, setup_home::checklist::work_zero};
    work_zero(state, Some(setup)).0 == Check::Set
}
