//! While a pointer button is down, no row of a page comes, goes or moves: what is pressed stays
//! under the pointer. The page takes its new state after the release.
//! Provenance: our own layout rule; no vendor material.

use egui::{Id, Ui};

/// `now`, or while a pointer button is down what this place (`key`) had before the press. The
/// default is the state in which nothing is shown, and it is not stored.
pub(in crate::egui_app) fn settled<T: Clone + Default + PartialEq + Send + Sync + 'static>(ui: &Ui, key: Id, now: T) -> T {
    let busy = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    let kept = || ui.data(|d| d.get_temp::<T>(key)).unwrap_or_default();
    if busy {
        let before = kept();
        if before != now {
            ui.ctx().request_repaint();
        }
        return before;
    }
    ui.data_mut(|d| {
        if now == T::default() {
            d.remove::<T>(key);
        } else {
            d.insert_temp(key, now.clone());
        }
    });
    now
}
