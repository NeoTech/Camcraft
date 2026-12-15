//! Background startup update-check watcher for the desktop UI (#2428 Part B).
//!
//! Runs one HTTP check off the UI thread on each native startup
//! (`run_windowed` only) and wakes the event loop once on completion so idle
//! frames never poll. A failed request does not advance the persisted
//! successful-check timestamp. Disabled in `wasm32` and in unit/headless runs.
//!
//! Provenance: our own thread + mpsc watcher matching `ai_chat::worker`;
//! no vendor material consulted.

use std::sync::{Arc, mpsc};

use camcraft_app::update_check::ReleaseInfo;

/// Event-loop wake callback invoked when the startup update check finishes.
pub(crate) type WakeFn = Arc<dyn Fn() + Send + Sync>;

/// Result sent back from the one-shot startup check thread to the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CheckOutcome {
    pub checked_at_utc: Option<u64>,
    pub update: Option<ReleaseInfo>,
}

/// Non-blocking receiver for the optional startup update check.
#[derive(Default)]
pub(crate) struct UpdateWatcher {
    rx: Option<mpsc::Receiver<CheckOutcome>>,
}

impl UpdateWatcher {
    /// Spawn a one-shot background thread at every native desktop startup when
    /// automatic update checks are enabled.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn spawn_at_launch(
        &mut self,
        check_for_updates: bool,
        current_version: &'static str,
        wake: WakeFn,
    ) {
        #[cfg(test)]
        {
            let _ = (check_for_updates, current_version, wake);
        }
        #[cfg(not(test))]
        {
            use camcraft_app::update_check::{current_unix_secs, fetch_latest_release};

            if self.rx.is_some() || !check_for_updates {
                return;
            }

            let Some(now_utc) = current_unix_secs() else {
                return;
            };
            let (tx, rx) = mpsc::channel();
            match std::thread::Builder::new()
                .name("camcraft-update-check".into())
                .spawn(move || {
                    let outcome = match fetch_latest_release(current_version) {
                        Ok(update) => CheckOutcome {
                            checked_at_utc: Some(now_utc),
                            update,
                        },
                        Err(err) => {
                            tracing::debug!(
                                "update check failed; the next launch will try again: {err}"
                            );
                            CheckOutcome {
                                checked_at_utc: None,
                                update: None,
                            }
                        }
                    };
                    let _ = tx.send(outcome);
                    wake();
                }) {
                Ok(_) => self.rx = Some(rx),
                Err(err) => tracing::debug!("update check thread not started: {err}"),
            }
        }
    }

    /// Poll once without blocking; drops the channel as soon as it finishes.
    pub(crate) fn poll(&mut self) -> Option<CheckOutcome> {
        let rx = self.rx.as_ref()?;
        match rx.try_recv() {
            Ok(outcome) => {
                self.rx = None;
                Some(outcome)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.rx = None;
                None
            }
        }
    }

    /// Drop any pending receiver at window shutdown.
    pub(crate) fn clear(&mut self) {
        self.rx = None;
    }

    #[cfg(test)]
    pub(crate) fn install_rx_for_test(&mut self, rx: mpsc::Receiver<CheckOutcome>) {
        self.rx = Some(rx);
    }
}
