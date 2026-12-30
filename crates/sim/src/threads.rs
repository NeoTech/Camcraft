//! #9979: how many threads one scan of the verifier may use. The thread that
//! runs a generation job installs the number with [`Scope::install`]; it knows
//! whether other jobs run beside it. The scan of the shank and the holder
//! reads it once. The findings and their order do not depend on it.
//!
//! Provenance: our own design, the same scope as [`crate::stop`]. The standard
//! library's scoped threads do the work. This crate is below
//! `camcraft_motion::parallel` and cannot name it.
//!
//! A thread with no scope (a test, a tool) reads on itself alone, and so does
//! the browser build, which has no threads.

use std::cell::Cell;

thread_local! {
    static THREADS: Cell<usize> = const { Cell::new(1) };
    static LAST: Cell<usize> = const { Cell::new(0) };
}

/// The number of threads for the scans of this thread while the scope lives.
/// Drop restores the number that was there before.
#[must_use = "the number is uninstalled when the scope drops"]
pub struct Scope {
    prev: usize,
}

impl Scope {
    /// Install `threads`; 0 counts as 1.
    pub fn install(threads: usize) -> Self {
        Self { prev: THREADS.with(|t| t.replace(threads.max(1))) }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let prev = self.prev;
        THREADS.with(|t| t.set(prev));
    }
}

/// The threads that a scan on this thread may use, itself included.
#[must_use]
pub fn current() -> usize {
    if cfg!(target_arch = "wasm32") { 1 } else { THREADS.with(Cell::get) }
}

/// The threads that the last scan of this thread asked for, itself included; 0
/// before its first one. The system can start fewer. A diagnostic: nothing is decided by it.
#[must_use]
pub fn last_scan() -> usize {
    LAST.with(Cell::get)
}

pub(crate) fn note_scan(threads: usize) {
    LAST.with(|t| t.set(threads));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_sets_the_number_and_restores_it() {
        assert_eq!(current(), 1, "no scope: this thread alone");
        {
            let _outer = Scope::install(6);
            {
                let _inner = Scope::install(0);
                assert_eq!(current(), 1, "0 is no number of threads");
            }
            assert_eq!(current(), 6);
            assert_eq!(std::thread::spawn(current).join().expect("a thread"), 1, "a scope is its thread's own");
        }
        assert_eq!(current(), 1);
    }
}
