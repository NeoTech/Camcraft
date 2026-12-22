//! `GenJob`'s settle step, split out of `job.rs` verbatim (#5013 refresh,
//! the 400-line law).

use std::sync::Arc;

use super::*;

impl GenJob {
    /// #3035: cut the staged rest grid into `prior`. `run_job` calls it
    /// first, so the stock simulation runs on the job's own thread; an
    /// error stays stored for the arm that reads the grid.
    pub(in crate::operation) fn settle_prior(&mut self) {
        if let Some(staged) = self.prior_staged.take() {
            self.prior = Some(staged.and_then(crate::rest::StagedPrior::simulate).map(Arc::new));
        }
    }
}
