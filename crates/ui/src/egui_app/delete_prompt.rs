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
    let ok = if ask.rows.is_empty() { kit_prompt::named("Delete", std::slice::from_ref(&ask.name)) } else { format!("Delete setup and {}", ask.rows_phrase()) };
    let labels = Labels { ok: &ok, left: None, cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::DocumentDelete);
    let revision = ask.revision;
    let goes = (!ask.rows.is_empty()).then(|| format!("Its {} go too: {}.", ask.rows_phrase(), ask.rows.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")));
    let answer = kit_prompt::ask(ctx, Id::unique("setup-delete-prompt"), ("delete", &format!("Delete {}?", ask.name), Tone::Danger), &labels, keys, |ui| {
        if let Some(goes) = &goes {
            kit_prompt::message(ui, goes.clone());
        }
        for (setup, ops) in &ask.takers {
            kit_prompt::message(ui, match ops {
                0 => format!("{setup} takes its stock from here."),
                1 => format!("{setup} takes its stock from here: 1 operation must be generated again."),
                n => format!("{setup} takes its stock from here: {n} operations must be generated again."),
            });
        }
        kit_prompt::message(ui, if goes.is_some() { "Undo brings the setup and everything that went with it back in one step." } else { "Undo brings the setup back in one step." });
    });
    if let Some(action) = answer {
        state.pending.push_back(CommandKind::AnswerDelete { revision, delete: action == Action::Ok });
    }
}
