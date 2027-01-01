//! The Issues rows of page lines that no longer print a reason (#6300, UI
//! audit #6292 group B): the Align to Z plane pick of a model, and the
//! Boundary group of a kind without a machining area. The page shows a
//! state word and "see Issues"; the reason is here. Derived at read time
//! from what the page already holds, so nothing grows.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::egui_app::layout::field_mark;
use crate::state::{State, UiTarget};

/// The rows of the open page, if any.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let mut out = Vec::new();
    if let Some(d) = crate::model_align_pick::live(state) {
        let fix = || Fix::ShowModel(d.model.clone());
        if let Some(why) = &d.refusal {
            out.push(IssueRow { level: Level::Failed, cause: format!("Align {} to Z plane: the pick was not taken: {why}", d.model), fix: fix(), op: None, say: Default::default() });
        }
        // An empty pick is the start of the work, so a Note; a pick that the
        // solve refuses is a failure.
        if let Some(Err(why)) = crate::model_align_pick::solved(state) {
            let level = if d.picks.is_empty() { Level::Note } else { Level::Failed };
            out.push(IssueRow { level, cause: format!("Align {} to Z plane: cannot apply: {why}", d.model), fix: fix(), op: None, say: Default::default() });
        }
    }
    let kind = state.op_ui.params.kind();
    if let (UiTarget::Operation(n), Some(why)) = (state.pane_target(), camcraft_app::operation::area_unsupported(kind))
        && *n == state.op_ui.name
        && state.op_ui.area.has_boundary_edits()
    {
        out.push(IssueRow { level: Level::Note, cause: format!("{n}: boundary settings do not apply to it: {why}."), fix: Fix::Open(n.clone()), op: Some(n.clone()), say: Default::default() });
    }
    if let UiTarget::Operation(n) = state.pane_target() {
        for hold in holds(state) {
            let fix = hold.field.map_or_else(|| Fix::Open(n.clone()), |key| Fix::Field(n.clone(), key));
            let cause = if hold.why.starts_with(&format!("{n}: ")) { hold.why } else { format!("{n}: Generate will be refused: {}", hold.why) };
            out.push(IssueRow { level: Level::Failed, cause, fix, op: Some(n.clone()), say: Default::default() });
        }
    }
    out
}

/// The word of the page while Generate would refuse what it shows.
pub(crate) const WILL_REFUSE: &str = "Generate will be refused";

/// One reason why Generate would refuse the open page as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hold {
    /// The group of the page that has the cause.
    pub section: usize,
    /// The field that fixes it, where one is known.
    pub field: Option<&'static str>,
    pub why: String,
}

/// What Generate would refuse on the open page, before a run: a height that does not
/// resolve, and a tool that is wider than its pocket. The page has the state word and a
/// mark at the group; the words are Issues rows ([`rows`]).
pub(crate) fn holds(state: &State) -> Vec<Hold> {
    look(state).0
}

/// The word of the page while the fit of the tool waits for the end of a pull.
pub(crate) const FIT_WAITS: &str = "The fit of the tool is checked at the end of the pull";

/// [`holds`], and whether the fit of the tool waits for the end of a pull ([`FIT_WAITS`]).
pub(crate) fn look(state: &State) -> (Vec<Hold>, bool) {
    use crate::egui_app::op_tabs::{SEC_GEO, SEC_HEIGHTS};
    use camcraft_app::{machining2d::GenError, model};
    let mut out = Vec::new();
    let UiTarget::Operation(n) = state.pane_target() else { return (out, false) };
    if n != state.op_ui.name {
        return (out, false);
    }
    let Some(live) = model::find_by_name(&state.world, &n).and_then(|e| model::operation_of(&state.world, &e)) else {
        return (out, false);
    };
    if let Some(why) = crate::operations::unresolved_note(&state.world, live.setup.as_deref(), Some(&state.op_ui.src()), &state.op_ui.params) {
        let names = [
            ("Clearance Z", GenError::CLEARANCE_FIELD),
            ("Retract Z", GenError::RETRACT_FIELD),
            ("Bottom", GenError::BOTTOM_FIELD),
            ("Top", field_mark::TOP),
            ("Cut Z", field_mark::CUT),
            ("Face floor stock", "Floor stock"),
        ];
        let field = names.into_iter().find(|(word, _)| why.starts_with(*word)).map(|(_, key)| key);
        // A height with a name of its own (a window, a parting plane) opens the group.
        let field = Some(field.unwrap_or(super::refusal_field::HEIGHTS));
        out.push(Hold { section: SEC_HEIGHTS, field, why });
    }
    // Generate applies the edits of the page first, so the advice reads the page. The boundary is
    // read from the document: with an edit of it the advice is that of the stored operation, and
    // also that of the page in the stored boundary. One too many is better than none.
    use crate::height_memo::pocket_fit::{self, Asks};
    let fit = |op: &camcraft_app::schema::Operation, asks| pocket_fit::advice(&state.world, &n, op, asks);
    let area_edited = state.op_ui.base.as_ref().is_some_and(|b| b.area != state.op_ui.area);
    let stored = if area_edited { fit(&live, Asks::Stored).note } else { None };
    let page = camcraft_app::schema::Operation { tool: state.op_ui.tool.clone(), src: state.op_ui.src(), params: state.op_ui.params.clone(), ..live };
    let pulled = pocket_fit::is_pulled(|| crate::egui_app::pages::page_id::of(state));
    let (why, waits) = match stored {
        Some(why) => (Some(why), false),
        None => {
            let now = fit(&page, Asks::Page { pulled });
            (now.note, now.waits)
        }
    };
    let waits = waits && why.is_none();
    out.extend(why.map(|why| Hold { section: SEC_GEO, field: None, why }));
    (out, waits)
}

/// Where a page keeps the reason of its unresolved height that is an Issues row.
const HEIGHT_REASON_ID: &str = "camcraft.height_reason";

/// Tell the height rows of this page which reason Issues has.
pub(crate) fn keep_reason(ui: &egui::Ui, holds: &[Hold]) {
    let why = holds.iter().find(|h| h.section == crate::egui_app::op_tabs::SEC_HEIGHTS).map(|h| h.why.clone());
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(HEIGHT_REASON_ID), why));
}

/// Whether the reason of the unresolved line `echo` is an Issues row: then its row has a
/// short mark. Any other reason stays on the page, so none is lost.
pub(crate) fn has_height_reason(ui: &egui::Ui, echo: &str) -> bool {
    let core = echo.trim_matches(['(', ')']).trim_start_matches("unresolved:").trim();
    let kept: Option<String> = ui.data(|d| d.get_temp::<Option<String>>(egui::Id::unique(HEIGHT_REASON_ID))).flatten();
    !core.is_empty() && kept.is_some_and(|why| why.contains(core))
}
