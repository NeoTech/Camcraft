//! #8275: the tool editor never drops an unapplied draft without a word.
//! Cancel, the way back, the list rail and the window's close button ask
//! first while the form, the holder, the body or the component stack draft
//! holds edits that are not applied (`State::unapplied_drafts`); so do the
//! doors that open another tool in the editor from outside it (`open_tool`:
//! Properties' Edit in library, a holder's users, a user holder's tools). The
//! page tabs and Close ask from the Holders page and from a holder's form too:
//! both keep the tool editor behind them. The form of a holder (or of a
//! component) asks for its own edits the same way. The kit
//! decision prompt (`kit_prompt`) names each draft; "Keep editing" (and
//! Escape, and its close button) keeps them, and only the confirm, which
//! names the tool, drops them and leaves. Enter answers nothing (#6176).
//! A clean editor leaves at once, as before.
//!
//! Provenance: our own glue over the kit prompt, after the editor's Delete
//! question (`delete_prompt`); no HSMWorks material involved.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use super::super::kit_prompt::{self, Labels, Prompt};
use crate::state::{LeaveEditor, State};

/// The question's Cancel: the drafts stay and the editor stays open.
pub(crate) const KEEP: &str = "Keep editing";
/// The verb of the confirm, before the tool's name.
pub(crate) const DISCARD: &str = "Discard";

/// The open tool, and its drafts by the names of their Apply buttons.
type ToolDrafts = (String, Vec<&'static str>);

/// The way `to` drops an edit that is not applied: of the open tool, or of
/// the form of a holder that stands over it.
pub(super) fn waits(state: &mut State, to: &LeaveEditor) -> bool {
    let (tool, form) = held(state, to);
    tool.is_some() || form.is_some()
}

/// What `to` would drop: the open tool with its drafts, and the name of the
/// holder or component whose form has changes. A door to another tool leaves
/// the form alone, and the form's own way back leaves the tool alone.
fn held(state: &mut State, to: &LeaveEditor) -> (Option<ToolDrafts>, Option<String>) {
    let drafts = if *to == LeaveEditor::Form { Vec::new() } else { state.unapplied_drafts() };
    let tool = state.tool_library.as_ref().and_then(|v| v.open_tool()).filter(|_| !drafts.is_empty()).map(str::to_owned);
    let form = !matches!(to, LeaveEditor::Tool(_)) && super::component_edit::changed(state);
    let form = state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()).filter(|_| form).map(|d| d.name.clone());
    (tool.map(|t| (t, drafts)), form)
}

/// Leave the editor as `to` asks, or, while a draft holds unapplied edits,
/// ask first. The question about a tool stands over the Tools page, so Keep
/// editing finds the drafts. A question already open is not asked again.
pub(super) fn leave(state: &mut State, to: LeaveEditor) {
    let (tool, form) = held(state, &to);
    if tool.is_none() && form.is_none() {
        return go(state, to);
    }
    if tool.is_some() {
        state.show_library_page(crate::state::LibraryPage::Tools);
    }
    if let Some(v) = state.tool_library.as_mut() {
        v.leave_ask = Some(to);
    }
}

/// #8275: a door that opens `name` in the editor. While the editor holds
/// unapplied drafts of another tool it asks first (and shows the Tools
/// page, so Keep editing finds the drafts); the same tool keeps its drafts
/// and is shown. Else the tool opens at once, as before.
pub(crate) fn open_tool(state: &mut State, name: &str) {
    let open = state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
    if open.is_none() || state.unapplied_drafts().is_empty() {
        return state.open_tool_in_library(name);
    }
    state.show_library_page(crate::state::LibraryPage::Tools);
    if open.as_deref() != Some(name) {
        leave(state, LeaveEditor::Tool(name.to_owned()));
    }
}

fn go(state: &mut State, to: LeaveEditor) {
    match to {
        LeaveEditor::List => {
            state.close_tool_in_library();
            super::component_edit::close(state);
            state.show_library_page(crate::state::LibraryPage::Tools);
        }
        LeaveEditor::Form => super::component_edit::close(state),
        LeaveEditor::Window => state.close_tool_library(),
        LeaveEditor::Tool(name) => state.open_tool_in_library(&name),
    }
}

/// Draw the question while one waits. A tool that is gone, or a draft
/// that another door applied, drops the question; the editor stays.
pub(super) fn show(ctx: &egui::Context, state: &mut State) {
    let Some(to) = state.tool_library.as_ref().and_then(|v| v.leave_ask.clone()) else {
        return;
    };
    let (tool, form) = held(state, &to);
    let names: Vec<String> = tool.iter().map(|(name, _)| name.clone()).chain(form.clone()).collect();
    if names.is_empty() {
        // Not a leave: a draft read at an older document is not unapplied
        // for one frame (`library_fields_changed`), so the editor stays.
        return drop_question(state);
    }
    let keys = kit_prompt::takes_keys(state, Prompt::ToolLibraryLeave);
    let ok = kit_prompt::named(DISCARD, &names);
    let labels = Labels { ok: &ok, left: None, cancel: KEEP };
    let title = format!("Unapplied changes in {}", names.join(" and "));
    let answer = kit_prompt::ask(ctx, Id::unique("tool-library-leave-prompt"), ("status_warning", title.as_str(), Tone::Warning), &labels, keys, |ui| {
        if let Some((name, drafts)) = &tool {
            kit_prompt::message(ui, message(name, drafts));
        }
        if let Some(name) = &form {
            kit_prompt::message(ui, form_message(name));
        }
    });
    match answer {
        Some(Action::Ok) => {
            drop_question(state);
            go(state, to);
        }
        Some(_) => drop_question(state),
        None => {}
    }
}

/// The question's text: each draft by the name of its Apply button.
#[must_use]
pub(crate) fn message(name: &str, drafts: &[&str]) -> String {
    format!(
        "The tool '{name}' has unapplied changes in {}. Apply writes them to the tool in one undo step; {DISCARD} drops them.",
        drafts.join(", ")
    )
}

/// The same for the form of a holder or a component.
#[must_use]
pub(crate) fn form_message(name: &str) -> String {
    format!("The form of '{name}' has unapplied changes. Apply writes them in one undo step; {DISCARD} drops them.")
}

fn drop_question(state: &mut State) {
    if let Some(v) = state.tool_library.as_mut() {
        v.leave_ask = None;
    }
}
