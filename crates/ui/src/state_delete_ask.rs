//! The question before a setup is deleted that has rows of the program (#9543
//! kept the refusal "move or delete it first" of the commands; the approved
//! version asked) or that other setups stand on: a later setup that takes its
//! stock from the deleted one must generate its operations again. The question
//! names what goes. The answer deletes the rows by the commands of `main` for
//! them, then the setup by its own command, in ONE undo step; when one of them
//! refuses, the group is rolled back and nothing is deleted. Only this window
//! asks: the MCP tool and the command keep the refusal.
//! Provenance: CamCraft's own setup and stock records; no vendor material.

use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::commands::Command;
use camcraft_app::{model, pattern_folder, program_entry, setup};

use crate::state::{ErrorScope, State};

/// A row of the program that goes with the setup.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RowKind {
    Operation,
    Folder,
    /// A Pause or Home entry.
    Entry,
}

/// What a delete of a setup changes for the setups that stay.
pub(crate) struct DeleteAsk {
    pub name: String,
    /// The history revision of the question: another edit makes it stale.
    pub revision: u64,
    /// The setups that take their stock from here, with their number of
    /// operations.
    pub takers: Vec<(String, usize)>,
    /// The rows of the program that machine in the setup and go with it, in
    /// list order.
    pub rows: Vec<(String, RowKind)>,
}

impl DeleteAsk {
    /// "Its operation goes too: Contour1." / "Its 3 operations go too: Face1, ...
    /// and 2 more." The names are the first six.
    pub(crate) fn goes_line(&self) -> String {
        let (subject, verb) = match self.rows.as_slice() {
            [(_, RowKind::Operation)] => ("operation".to_owned(), "goes"),
            [(_, RowKind::Folder)] => ("folder".to_owned(), "goes"),
            [(_, RowKind::Entry)] => ("pause or home row".to_owned(), "goes"),
            _ => (self.rows_phrase(), "go"),
        };
        let names: Vec<&str> = self.rows.iter().take(6).map(|(n, _)| n.as_str()).collect();
        let list = match self.rows.len().saturating_sub(6) {
            0 => names.join(", "),
            more => format!("{} and {more} more", names.join(", ")),
        };
        format!("Its {subject} {verb} too: {list}.")
    }

    /// "3 operations", "1 operation and 1 folder": what the button says goes.
    pub(crate) fn rows_phrase(&self) -> String {
        let count = |k: RowKind| self.rows.iter().filter(|(_, r)| *r == k).count();
        let part = |n: usize, one: &str, many: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            n => Some(format!("{n} {many}")),
        };
        let parts: Vec<String> = [
            part(count(RowKind::Operation), "operation", "operations"),
            part(count(RowKind::Folder), "folder", "folders"),
            part(count(RowKind::Entry), "pause or home row", "pause or home rows"),
        ]
        .into_iter()
        .flatten()
        .collect();
        parts.join(" and ")
    }
}

impl State {
    /// The setups that stay and stand on the stock of `gone`, directly or
    /// through a setup between them.
    fn stock_takers(&self, gone: &str) -> Vec<(String, usize)> {
        let w = &self.world;
        let names = setup::names(w);
        let mut out = Vec::new();
        for (i, name) in names.iter().enumerate().filter(|(_, n)| n.as_str() != gone) {
            let mut chain = (1..=i).rev().take_while(|&at| setup_stock::effective(w, &names[at]) == Some(StockSource::FromPrevious));
            if chain.any(|at| names[at - 1] == gone) {
                let ops = setup::operation_order(w)
                    .iter()
                    .filter(|(_, e)| setup::belongs(w, program_entry::declared_setup(w, e).as_deref(), name))
                    .count();
                out.push((name.clone(), ops));
            }
        }
        out
    }

    /// The rows of the program that machine in `name`, in list order.
    fn rows_of_setup(&self, name: &str) -> Vec<(String, RowKind)> {
        let w = &self.world;
        let kind = |e: &flecs_ecs::prelude::Entity| {
            if model::is_operation(w, e) {
                RowKind::Operation
            } else if pattern_folder::is_pattern(w, e) {
                RowKind::Folder
            } else {
                RowKind::Entry
            }
        };
        program_entry::sequence(w)
            .into_iter()
            .filter(|(_, e)| setup::belongs(w, program_entry::declared_setup(w, e).as_deref(), name))
            .map(|(n, e)| {
                let k = kind(&e);
                (n, k)
            })
            .collect()
    }

    /// Delete the setup `name`, after the question when rows go with it or a
    /// setup takes its stock.
    pub(crate) fn request_setup_delete(&mut self, name: &str) {
        let takers = self.stock_takers(name);
        let rows = self.rows_of_setup(name);
        // A refusal of the command comes first: no answer ends in one.
        let refused = self.only_setup_refusal(name).is_some() || (rows.is_empty() && camcraft_app::commands::DeleteSetup::new(&self.world, name).is_err());
        if (takers.is_empty() && rows.is_empty()) || refused {
            return self.delete_setup_named(name);
        }
        self.delete_ask = Some(DeleteAsk { name: name.to_owned(), revision: self.history.revision().get(), takers, rows });
    }

    /// The rows and then the setup, as one undo step. Each delete is the
    /// command of `main` for its kind, built against the document as the one
    /// before it left it; the first refusal rolls the whole group back.
    fn delete_setup_with_rows(&mut self, name: &str, rows: &[(String, RowKind)]) {
        use camcraft_app::commands::{DeleteEntity, DeleteOperation, DeletePatternFolder, DeleteSetup};
        if let Some(why) = self.only_setup_refusal(name) {
            return self.refuse(ErrorScope::Setup, format!("setup not deleted: {why}"));
        }
        // A row that cannot come back by Undo stops it before anything moves.
        for (row, _) in rows.iter().filter(|(_, k)| *k == RowKind::Operation) {
            if let Some(why) = DeleteOperation::new(&self.world, row).ok().and_then(|c| c.undo_refusal()) {
                return self.refuse(ErrorScope::Setup, format!("setup not deleted: {row}: {why}"));
            }
        }
        let draft = self.pending_delete_draft();
        self.history.begin_group(format!("Delete {name} and its rows"));
        let mut failed: Option<String> = None;
        // Operations first: a folder then has no member left to keep.
        let order = rows.iter().filter(|(_, k)| *k == RowKind::Operation).chain(rows.iter().filter(|(_, k)| *k != RowKind::Operation));
        for (row, kind) in order {
            let done = match kind {
                RowKind::Operation => DeleteOperation::new(&self.world, row).map(|c| self.history.execute(&self.world, c)),
                RowKind::Folder => DeletePatternFolder::new(&self.world, row).map(|c| self.history.execute(&self.world, c)),
                RowKind::Entry => DeleteEntity::new(&self.world, row).map(|c| self.history.execute(&self.world, c)),
            };
            if let Err(err) = done {
                failed = Some(format!("{row}: {err}"));
                break;
            }
        }
        if failed.is_none() {
            match DeleteSetup::new(&self.world, name) {
                Ok(command) => self.history.execute(&self.world, command),
                Err(err) => failed = Some(err.to_string()),
            }
        }
        if let Some(why) = failed {
            self.history.rollback_group(&self.world);
            return self.refuse(ErrorScope::Setup, format!("setup not deleted: {why}. Nothing was deleted."));
        }
        self.history.commit_group();
        self.keep_deleted_draft(draft);
        self.doc_version += 1;
        *self.status = format!("deleted setup {name} and {}", DeleteAsk { name: String::new(), revision: 0, takers: Vec::new(), rows: rows.to_vec() }.rows_phrase());
    }

    pub(crate) fn answer_delete(&mut self, revision: u64, delete: bool) {
        let Some(ask) = self.delete_ask.take() else { return };
        if !delete {
            return;
        }
        if revision != ask.revision || revision != self.history.revision().get() {
            return self.refuse(crate::state::ErrorScope::Setup, "Document changed. Select the setup again to delete it.".into());
        }
        if ask.rows.is_empty() {
            self.delete_setup_named(&ask.name);
        } else {
            self.delete_setup_with_rows(&ask.name, &ask.rows);
        }
    }
}

#[cfg(test)]
#[path = "state_delete_setup_tests.rs"]
mod tests;
