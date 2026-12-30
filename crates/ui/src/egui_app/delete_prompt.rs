//! The question before a setup is deleted that other setups take their stock
//! from. It names what must be generated again. Cancel, Escape and the close
//! button change nothing; Enter answers nothing (a decision prompt, #6176).
//! Provenance: our own layout over the kit's `Confirm` (`kit_prompt`).

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use super::super::kit_prompt::{self, Labels, Prompt};
use crate::state::{CommandKind, State};

pub(super) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(ask) = state.delete_ask.as_ref() else { return };
    let ok = kit_prompt::named("Delete", std::slice::from_ref(&ask.name));
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::DocumentDelete);
    let revision = ask.revision;
    let answer = kit_prompt::ask(ctx, Id::unique("setup-delete-prompt"), ("delete", &format!("Delete {}?", ask.name), Tone::Danger), &labels, keys, |ui| {
        for (setup, ops) in &ask.takers {
            kit_prompt::message(ui, match ops {
                0 => format!("{setup} takes its stock from here."),
                1 => format!("{setup} takes its stock from here: 1 operation must be generated again."),
                n => format!("{setup} takes its stock from here: {n} operations must be generated again."),
            });
        }
        kit_prompt::message(ui, "Undo brings the setup back in one step.");
    });
    if let Some(action) = answer {
        state.pending.push_back(CommandKind::AnswerDelete { revision, delete: action == Action::Ok });
    }
}
