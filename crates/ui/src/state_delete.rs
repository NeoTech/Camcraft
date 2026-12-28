//! #5860: the two GUI deletes (Delete Selected, delete by name). Each
//! builds its command through `DeleteEntity::unreferenced`, the check that
//! the MCP `delete_model` runs: a model that an operation or a from-model
//! stock still uses stays, and the status line names that user.
//! Provenance: our own code over our own command layer; no vendor material.

use camcraft_app::commands::DeleteEntity;
use camcraft_app::commands::delete_entity::{last_part_loss, user_of};

use crate::state::{ErrorScope, State};

#[cfg(test)]
#[path = "state_delete_tests.rs"]
mod tests;

impl State {
    /// Delete each selected entity, one undo step for each. A refused one
    /// stays: the status line names its user, and the reason with the way
    /// out is the "Delete" row of the Issues card.
    pub(crate) fn delete_selected_entities(&mut self) {
        self.delete_things(&self.selected_names());
    }

    pub(crate) fn delete_things(&mut self, names: &[String]) {
        let mut done: Vec<String> = Vec::new();
        let mut kept = None;
        let mut lost = None;
        // One Undo takes back all that this one key press or click deleted.
        delete_group(self, true);
        for name in names.iter().cloned() {
            let loss = last_part_loss(&self.world, &name);
            match DeleteEntity::unreferenced(&self.world, &name) {
                Ok(command) => {
                    self.execute_delete(command);
                    done.push(name);
                    if loss.is_some() {
                        lost = loss;
                    }
                }
                Err(err) => {
                    let word = match user_of(&self.world, &name) {
                        Some(user) => format!("{name} is used by {user}: not deleted"),
                        None => "delete failed".to_owned(),
                    };
                    kept = Some((word, err.to_string()));
                }
            }
        }
        delete_group(self, false);
        if !done.is_empty() {
            self.doc_version += 1;
            self.drop_gone_picks();
            *self.status = match lost {
                Some(line) => format!("deleted {}: {line}", done.join(", ")),
                None => format!("deleted {}", done.join(", ")),
            };
            self.note_deletion();
        }
        match kept {
            Some((word, reason)) => self.fail("Delete", &word, reason),
            None if !done.is_empty() => self.clear_reason("Delete"),
            None => {}
        }
    }

    /// Delete the entity named `name` (a Browser or page action), or refuse
    /// with the command's own words on the status line.
    pub(crate) fn delete_by_name(&mut self, name: &str) {
        let loss = last_part_loss(&self.world, name);
        match DeleteEntity::unreferenced(&self.world, name) {
            Ok(command) => {
                self.execute_delete(command);
                self.doc_version += 1;
                *self.status = match loss {
                    Some(line) => format!("deleted {name}: {line}"),
                    None => format!("deleted {name}"),
                };
                self.note_deletion();
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("delete failed: {err}")),
        }
    }

    /// Remember the delete that the status line now tells of.
    pub(crate) fn note_deletion(&mut self) {
        self.delete_notice = Some((self.status.serial(), self.history.revision().get()));
    }

    /// The revision that the Undo of the message takes back; `None` when
    /// another message or another edit came after the delete.
    pub(crate) fn delete_undo(&self) -> Option<u64> {
        let (serial, revision) = self.delete_notice?;
        (serial == self.status.serial() && revision == self.history.revision().get()).then_some(revision)
    }

    /// The Undo button of the message: it takes back the delete, and only
    /// that one. A message that is out of date does nothing and says so.
    pub(crate) fn undo_delete(&mut self, revision: u64) {
        if self.delete_undo() != Some(revision) {
            *self.status = "Nothing was undone: the project changed after the delete.".into();
            return;
        }
        self.delete_notice = None;
        self.apply_undo();
    }
}

/// Open or close the undo group of one delete action.
fn delete_group(state: &mut State, open: bool) {
    if open {
        state.history.begin_group("Delete");
    } else {
        state.history.commit_group();
    }
}
