//! For the tests: the n-th height that a page draws next gets a reference that does not resolve.
//! Provenance: our own test helper.

use std::cell::Cell;

use camcraft_app::operation::{Height, HeightReference};

thread_local! {
    static NTH: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Unset the height `n` (from 0) of the next heights that are drawn.
pub(in crate::egui_app) fn ask(n: usize) {
    NTH.set(Some(n));
}

/// Whether the asked height was drawn; the question ends.
pub(in crate::egui_app) fn done() -> bool {
    NTH.take().is_none()
}

pub(in crate::egui_app) fn take(h: &mut Height) {
    match NTH.get() {
        Some(0) => {
            NTH.set(None);
            *h = Height { reference: HeightReference::TopOfSelection, offset: 1.0 };
        }
        Some(n) => NTH.set(Some(n - 1)),
        None => {}
    }
}
