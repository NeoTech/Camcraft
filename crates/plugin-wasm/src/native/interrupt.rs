//! The deadline and the cancel of a run: a worker thread ticks the engine's epoch while the guest runs, and
//! the store's epoch callback stops the guest when the deadline has passed or the user cancelled.
//! Provenance: wasmtime's epoch interruption (docs.wasmtime.dev, "Interrupting WebAssembly execution");
//! CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md). Written fresh.

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use camcraft_plugin::{Limit, PluginError};
use wasmtime::{Engine, Store, UpdateDeadline};

use super::host::State;

/// The time between two epoch ticks. A deadline is met to about this time.
const TICK: Duration = Duration::from_millis(10);

/// Makes the store stop at the deadline (from now) or at a cancel.
pub(crate) fn arm(store: &mut Store<State>, deadline_ms: u64, cancel: std::sync::Arc<std::sync::atomic::AtomicBool>) {
    let deadline = Instant::now() + Duration::from_millis(deadline_ms);
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(move |mut context| {
        let state = context.data_mut();
        if cancel.load(Ordering::Relaxed) {
            return Err(state.fail(PluginError::Cancelled));
        }
        if Instant::now() >= deadline {
            return Err(state.fail(PluginError::LimitExceeded { limit: Limit::Deadline, allowed: deadline_ms }));
        }
        Ok(UpdateDeadline::Continue(1))
    });
}

/// Runs `call` while a worker thread ticks the epoch of `engine`. The worker stops when `call` returns.
pub(crate) fn with_ticks<T>(engine: &Engine, call: impl FnOnce() -> T) -> Result<T, PluginError> {
    let (stop, stopped) = mpsc::channel::<()>();
    let ticker = engine.clone();
    let worker = std::thread::Builder::new()
        .name("camcraft-plugin-epoch".into())
        .spawn(move || {
            while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(TICK) {
                ticker.increment_epoch();
            }
        })
        .map_err(|e| PluginError::Trap(format!("the deadline thread cannot start: {e}")))?;
    let out = call();
    // A send error means that the worker has stopped already; the join below waits for it in both cases.
    let _ = stop.send(());
    worker.join().map_err(|_| PluginError::Trap("the deadline thread stopped with an error".into()))?;
    Ok(out)
}
