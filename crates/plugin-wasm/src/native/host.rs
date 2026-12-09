//! The store data of one run and the host side of the `log`, `control` and `clock` interfaces: each call
//! counts against the host-call limit, and the memory limiter stops growth over the granted memory.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md); wasmtime's
//! `ResourceLimiter` trait (docs.rs/wasmtime). Written fresh.

use std::sync::atomic::Ordering;
use std::time::Instant;

use camcraft_plugin::{Effective, Limit, Limits, MAX_JSON_BYTES, PluginError};

use super::bindings::camcraft::plugin::{clock, control, log, types};
use super::output::{LogLevel, LogLine};
use super::run::RunControl;
use super::source::Source;

/// The most table elements of one table. Our WIT needs no large tables.
const MAX_TABLE_ELEMENTS: usize = 10_000;
/// The longest text that the host keeps from one log line or progress message.
pub(crate) const MAX_LINE_CHARS: usize = 1_024;

/// Stops linear memory growth over the granted memory with a trap, and limits the instances, tables and
/// memories that a component can make.
pub(crate) struct Limiter {
    max_memory_bytes: usize,
    /// True when the plugin asked for more memory than it was given.
    pub(crate) memory_hit: bool,
}

impl Limiter {
    pub(crate) fn new(limits: &Limits) -> Limiter {
        let bytes = limits.memory_mib.saturating_mul(1024 * 1024);
        Limiter { max_memory_bytes: usize::try_from(bytes).unwrap_or(usize::MAX), memory_hit: false }
    }
}

impl wasmtime::ResourceLimiter for Limiter {
    fn memory_growing(&mut self, _current: usize, desired: usize, _maximum: Option<usize>) -> wasmtime::Result<bool> {
        if desired > self.max_memory_bytes {
            self.memory_hit = true;
            return Err(wasmtime::Error::msg("the plugin asked for more memory than it was given"));
        }
        Ok(true)
    }

    fn table_growing(&mut self, _current: usize, desired: usize, _maximum: Option<usize>) -> wasmtime::Result<bool> {
        Ok(desired <= MAX_TABLE_ELEMENTS)
    }

    fn instances(&self) -> usize {
        64
    }

    fn tables(&self) -> usize {
        64
    }

    fn memories(&self) -> usize {
        4
    }
}

/// The data of the store of one run.
pub(crate) struct State {
    pub(crate) limiter: Limiter,
    pub(crate) source: Box<dyn Source>,
    /// The plugin may read the files next to the imported file.
    pub(crate) input_folder: bool,
    control: RunControl,
    started: Instant,
    host_calls_left: u64,
    host_calls: u64,
    pub(crate) log: Vec<LogLine>,
    log_bytes: u64,
    /// The bytes that the plugin wrote through `model.write`.
    pub(crate) model: Vec<u8>,
    /// The first refusal that the host raised. It is the error of the run, also when the plugin goes on and
    /// returns a result.
    pub(crate) failed: Option<PluginError>,
}

impl State {
    pub(crate) fn new(effective: &Effective, source: Box<dyn Source>, control: RunControl) -> State {
        let limits = &effective.limits;
        State {
            limiter: Limiter::new(limits),
            source,
            input_folder: effective.input_folder,
            control,
            started: Instant::now(),
            host_calls_left: limits.host_calls,
            host_calls: limits.host_calls,
            log: Vec::new(),
            log_bytes: 0,
            model: Vec::new(),
            failed: None,
        }
    }

    /// Counts one host call. Over the limit, the run stops with `limit exceeded: host_calls`.
    pub(crate) fn count(&mut self) -> wasmtime::Result<()> {
        if self.host_calls_left == 0 {
            let error = PluginError::LimitExceeded { limit: Limit::HostCalls, allowed: self.host_calls };
            return Err(self.fail(error));
        }
        self.host_calls_left -= 1;
        Ok(())
    }

    /// Records the refusal and gives the trap that stops the guest.
    pub(crate) fn fail(&mut self, error: PluginError) -> wasmtime::Error {
        let text = error.to_string();
        self.failed.get_or_insert(error);
        wasmtime::Error::msg(text)
    }

    /// Records a limit refusal as the error of the run, and gives it to the plugin as its error too. The run
    /// fails also when the plugin goes on and returns a result: its output is not complete.
    pub(crate) fn poison_limit(&mut self, limit: Limit, allowed: u64) -> types::PluginError {
        let error = PluginError::LimitExceeded { limit, allowed };
        let text = error.to_string();
        self.failed.get_or_insert(error);
        types::PluginError::LimitExceeded(text)
    }
}

/// At most `MAX_LINE_CHARS` characters of a text from the plugin.
pub(crate) fn short(text: &str) -> String {
    text.chars().take(MAX_LINE_CHARS).collect()
}

impl types::Host for State {}

impl log::Host for State {
    fn log(&mut self, level: log::Level, message: String) -> wasmtime::Result<()> {
        self.count()?;
        let text = short(&message);
        let bytes = text.len() as u64;
        if self.log_bytes.saturating_add(bytes) > MAX_JSON_BYTES {
            return Ok(());
        }
        self.log_bytes += bytes;
        let level = match level {
            log::Level::Debug => LogLevel::Debug,
            log::Level::Info => LogLevel::Info,
            log::Level::Warn => LogLevel::Warn,
            log::Level::Error => LogLevel::Error,
        };
        self.log.push(LogLine { level, text });
        Ok(())
    }
}

impl control::Host for State {
    fn progress(&mut self, fraction: f32, message: String) -> wasmtime::Result<()> {
        self.count()?;
        if fraction.is_finite() {
            self.control.progress.store(fraction.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
        if let Ok(mut shown) = self.control.message.lock() {
            *shown = short(&message);
        }
        Ok(())
    }

    fn cancelled(&mut self) -> wasmtime::Result<bool> {
        self.count()?;
        Ok(self.control.cancel.load(Ordering::Relaxed))
    }
}

impl clock::Host for State {
    fn now(&mut self) -> wasmtime::Result<u64> {
        self.count()?;
        Ok(u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX))
    }
}
