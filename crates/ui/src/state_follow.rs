//! What follows the document after the commands of a frame: things that no
//! command knows of, because they come from what the document says now.
//! Each one keeps what it saw last and does nothing while that stands.
//! Provenance: our own document law; no vendor material.

use crate::state::{CommandKind, State};

#[path = "state_stock_follow.rs"]
mod stock;

/// What each follower saw at its last look.
#[derive(Default)]
pub(crate) struct Follow {
    /// The proposed stocks: each is a block around the parts.
    proposals: stock::ProposalsSeen,
    /// A number field with the focus holds a value that is not in the
    /// document yet; Quit, Close and Activate wait for it (`hold_for_caret`).
    caret: Caret,
}

/// The state of a value that is still under the caret.
#[derive(Default)]
struct Caret {
    /// A number field has the focus, as the shell saw at the last frame.
    focus: bool,
    /// The shell is to take the focus from the field, so that it commits.
    blur: bool,
    /// What waits, and the passes that it still waits.
    held: Vec<(CommandKind, u8)>,
}

impl State {
    pub(crate) fn follow_the_document(&mut self) {
        self.follow_with_proposed_stock();
    }
}

impl State {
    /// A Quit, Close or Activate that comes while a number field has the focus
    /// waits for the field to give its value up: the document is dirty, or not,
    /// only after the value landed. Gives the action back when it may run now.
    pub(crate) fn hold_for_caret(&mut self, action: CommandKind) -> Option<CommandKind> {
        let caret = &mut self.follow.caret;
        if caret.focus && matches!(action, CommandKind::ActivateDocument(_) | CommandKind::CloseDocument(_) | CommandKind::Quit) {
            (caret.focus, caret.blur) = (false, true);
            caret.held.push((action, 2));
            return None;
        }
        Some(action)
    }

    /// What waited for a field is queued again after its passes.
    pub(crate) fn release_held_for_caret(&mut self) {
        for (action, passes) in std::mem::take(&mut self.follow.caret.held) {
            if passes <= 1 {
                self.pending.push_back(action);
            } else {
                self.follow.caret.held.push((action, passes - 1));
            }
        }
    }

    /// Each frame: whether a number field has the focus now. True when the
    /// shell is to take the focus from it.
    pub(crate) fn caret_frame(&mut self, focus: bool) -> bool {
        self.follow.caret.focus = focus;
        std::mem::take(&mut self.follow.caret.blur)
    }
}
