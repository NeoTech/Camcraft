//! The places of the numbers that were typed on a page: the address of the value that each
//! field writes. A page that keeps who gave a number asks this after its rows, so the typing
//! is the mark, also where the number is the one that stood there, and no row is known by
//! its name.
//! Provenance: our own form law over egui's temp memory.

use egui::{Id, Ui};

fn key() -> Id {
    Id::unique("numeric_typed_places")
}

/// A field took a typed number for `value`.
pub(super) fn note(ui: &Ui, value: &f64) {
    ui.data_mut(|d| d.get_temp_mut_or_default::<Vec<usize>>(key()).push(std::ptr::from_ref(value).addr()));
}

/// The places since the last call.
pub(in crate::egui_app) fn take(ui: &Ui) -> Vec<usize> {
    ui.data_mut(|d| d.remove_temp::<Vec<usize>>(key())).unwrap_or_default()
}
