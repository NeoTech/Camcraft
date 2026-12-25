//! What a CamCraft project gives the check (#2587), read on a worker thread:
//! `camcraft-cli` writes the sim job first, which can take seconds.
//! Provenance: our own code over `std::thread`.

use std::thread::{Builder, JoinHandle};

/// A read of a project, running or ended.
#[derive(Debug)]
pub struct ProjectRead {
    worker: Option<JoinHandle<Result<Vec<String>, String>>>,
    result: Option<Result<Vec<String>, String>>,
}

impl ProjectRead {
    pub(super) fn spawn(work: impl FnOnce() -> Result<Vec<String>, String> + Send + 'static) -> Self {
        match Builder::new().name("project".to_owned()).spawn(work) {
            Ok(worker) => Self { worker: Some(worker), result: None },
            Err(e) => Self { worker: None, result: Some(Err(format!("the read did not start: {e}"))) },
        }
    }

    /// The lines that describe the job, the refusal, or `None` while it runs.
    pub fn poll(&mut self) -> Option<Result<&[String], &str>> {
        if let Some(worker) = self.worker.take_if(|w| w.is_finished()) {
            self.result = Some(worker.join().unwrap_or_else(|_| Err("the read stopped with an internal error".to_owned())));
        }
        self.result.as_ref().map(|r| r.as_deref().map_err(String::as_str))
    }
}
