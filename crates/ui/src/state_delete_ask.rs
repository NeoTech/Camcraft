//! The question before a setup is deleted that other setups stand on: a later
//! setup that takes its stock from the deleted one must generate its
//! operations again. The delete itself is the command's, with all its refusals
//! (an operation that machines in the setup keeps it); the question only names
//! what changes. The answer is one undo step.
//! Provenance: CamCraft's own setup and stock records; no vendor material.

use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::{program_entry, setup};

use crate::state::State;

/// What a delete of a setup changes for the setups that stay.
pub(crate) struct DeleteAsk {
    pub name: String,
    /// The history revision of the question: another edit makes it stale.
    pub revision: u64,
    /// The setups that take their stock from here, with their number of
    /// operations.
    pub takers: Vec<(String, usize)>,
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

    /// Delete the setup `name`, after the question when a setup takes its stock.
    pub(crate) fn request_setup_delete(&mut self, name: &str) {
        let takers = self.stock_takers(name);
        // A refusal of the command comes first: no answer ends in one.
        if takers.is_empty() || self.only_setup_refusal(name).is_some() || camcraft_app::commands::DeleteSetup::new(&self.world, name).is_err() {
            return self.delete_setup_named(name);
        }
        self.delete_ask = Some(DeleteAsk { name: name.to_owned(), revision: self.history.revision().get(), takers });
    }

    pub(crate) fn answer_delete(&mut self, revision: u64, delete: bool) {
        let Some(ask) = self.delete_ask.take() else { return };
        if !delete {
            return;
        }
        if revision != ask.revision || revision != self.history.revision().get() {
            return self.refuse(crate::state::ErrorScope::Setup, "Document changed. Select the setup again to delete it.".into());
        }
        self.delete_setup_named(&ask.name);
    }
}
