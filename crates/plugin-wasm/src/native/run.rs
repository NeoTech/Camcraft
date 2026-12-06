//! One importer run: the approval check, the input checks, the compile, the import check, the link of
//! the host interfaces of the WIT file (no WASI), the limits, the call, and the map of traps to `PluginError`.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md), which mirrors the run
//! order of SolidCraft's published plugin runtime (MIT OR Apache-2.0); the wasmtime embedding API
//! (docs.rs/wasmtime). Written fresh.

use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Arc, Mutex};

use camcraft_plugin::{Effective, EntryKind, Grant, Limit, Limits, MAX_JSON_BYTES, Package, PluginError};
use wasmtime::component::{Component, HasSelf, Linker};
use wasmtime::{Config, Engine, Store, Trap};

use super::bindings::ImporterPlugin;
use super::bindings::camcraft::plugin::source::FileInfo;
use super::host::State;
use super::output::{ImportOutput, accept, guest_error};
use super::source::Source;
use super::{imports, interrupt};

/// Native stack for the run thread on top of the guest's stack limit: room for wasmtime and the host.
const HOST_STACK_BYTES: usize = 4 * 1024 * 1024;

/// The cancel flag and the progress of one run, shared with the caller (a dialog, a CLI).
#[derive(Debug, Clone, Default)]
pub struct RunControl {
    /// Set to true to stop the run. The run stops at the next epoch tick with `Cancelled`.
    pub cancel: Arc<AtomicBool>,
    /// The last progress that the plugin gave, 0.0 to 1.0, as `f32::to_bits`.
    pub progress: Arc<AtomicU32>,
    /// The last progress message that the plugin gave, at most 1,024 characters.
    pub message: Arc<Mutex<String>>,
}

/// Runs the importer entry `entry` of `package` on `source` with the JSON object `options`.
///
/// The grant is checked first: a package whose bytes changed after the approval does not compile.
/// Then the entry, the options (a JSON object of at most 1 MiB) and the component are checked, and each
/// import is checked by name before the component is linked. The run gets the limits and the
/// `input_folder` permission of the grant.
pub fn run_importer(
    package: &Package,
    grant: &Grant,
    source: Box<dyn Source>,
    entry: &str,
    options: &str,
    control: &RunControl,
) -> Result<ImportOutput, PluginError> {
    let effective = grant.effective(package)?;
    let limits = effective.limits;
    match package.manifest.entry(entry) {
        Some(e) if e.kind == EntryKind::Importer => {}
        Some(_) => return Err(PluginError::InvalidInput(format!("the entry `{entry}` is not an importer"))),
        None => return Err(PluginError::InvalidInput(format!("the plugin has no entry `{entry}`"))),
    }
    if options.len() as u64 > MAX_JSON_BYTES {
        return Err(PluginError::LimitExceeded { limit: Limit::JsonSize, allowed: MAX_JSON_BYTES });
    }
    if !is_json_object(options) {
        return Err(PluginError::InvalidInput("the options must be one JSON object".into()));
    }
    let stack_bytes = usize::try_from(limits.stack_kib.saturating_mul(1024)).unwrap_or(usize::MAX);
    let control = control.clone();
    std::thread::scope(|scope| {
        let runner = std::thread::Builder::new()
            .name("camcraft-plugin-run".into())
            .stack_size(stack_bytes.saturating_add(HOST_STACK_BYTES))
            .spawn_scoped(scope, move || run(package, &effective, source, entry, options, control));
        match runner {
            Ok(handle) => handle.join().unwrap_or_else(|_| Err(PluginError::Trap("the plugin runner stopped".into()))),
            Err(e) => Err(PluginError::Trap(format!("the plugin runner cannot start: {e}"))),
        }
    })
}

/// The install check of a component: it must be a WebAssembly component, it may import only the
/// interfaces of the WIT file (a network interface is `PermissionDenied`) and it must export the importer.
/// The component is compiled and its imports are read; no plugin code runs, and no approval is needed.
pub fn check_component(package: &Package) -> Result<(), PluginError> {
    let engine = engine(&Limits::DEFAULT)?;
    let component = compile(&engine, package)?;
    imports::check(&engine, &component)
}

fn compile(engine: &Engine, package: &Package) -> Result<Component, PluginError> {
    Component::new(engine, package.component_bytes())
        .map_err(|e| PluginError::InvalidInput(format!("the plugin is not a valid WebAssembly component: {e}")))
}

fn engine(limits: &Limits) -> Result<Engine, PluginError> {
    let stack = usize::try_from(limits.stack_kib.saturating_mul(1024)).unwrap_or(usize::MAX);
    let mut config = Config::new();
    // wasmtime refuses a `max_wasm_stack` over `async_stack_size` (2 MiB by default) also without async
    // support. No async stack is made here; the value only lets a grant of more than 2 MiB through.
    config
        .wasm_component_model(true)
        .consume_fuel(true)
        .epoch_interruption(true)
        .async_stack_size(stack.saturating_add(HOST_STACK_BYTES))
        .max_wasm_stack(stack);
    Engine::new(&config).map_err(|e| PluginError::Unsupported(format!("the WebAssembly engine cannot start: {e}")))
}

fn run(
    package: &Package,
    effective: &Effective,
    mut source: Box<dyn Source>,
    entry: &str,
    options: &str,
    control: RunControl,
) -> Result<ImportOutput, PluginError> {
    let limits = &effective.limits;
    let size = source.size("").ok().flatten().unwrap_or(0);
    let file = FileInfo { name: source.name(), size };
    // The WIT `json` type is a `String` in the bindings.
    let options = options.to_string();
    let engine = engine(limits)?;
    let component = compile(&engine, package)?;
    imports::check(&engine, &component)?;
    let mut linker: Linker<State> = Linker::new(&engine);
    ImporterPlugin::add_to_linker::<State, HasSelf<State>>(&mut linker, |state| state)
        .map_err(|e| PluginError::Trap(format!("the host interfaces cannot be linked: {e}")))?;
    let cancel = control.cancel.clone();
    let mut store = Store::new(&engine, State::new(effective, source, control));
    store.limiter(|state| &mut state.limiter);
    store.set_fuel(limits.fuel).map_err(|e| PluginError::Trap(format!("fuel cannot be set: {e}")))?;
    interrupt::arm(&mut store, limits.deadline_ms, cancel);
    let called = interrupt::with_ticks(&engine, || {
        let plugin = ImporterPlugin::instantiate(&mut store, &component, &linker)?;
        plugin.camcraft_plugin_importer().call_import_file(&mut store, entry, &file, &options)
    })?;
    let state = store.data_mut();
    if let Some(refusal) = state.failed.take() {
        return Err(refusal);
    }
    match called {
        Ok(Ok(report)) => accept(&report, std::mem::take(&mut state.model), std::mem::take(&mut state.log)),
        Ok(Err(error)) => Err(guest_error(error)),
        Err(trap) => Err(failure(state, limits, &trap)),
    }
}

/// True for one JSON object. The host does not read the options; the plugin does.
fn is_json_object(text: &str) -> bool {
    matches!(serde_json::from_str::<serde_json::Value>(text), Ok(serde_json::Value::Object(_)))
}

/// The refusal for a run that stopped with a trap or a link error.
fn failure(state: &mut State, limits: &Limits, error: &wasmtime::Error) -> PluginError {
    if let Some(refusal) = state.failed.take() {
        return refusal;
    }
    if state.limiter.memory_hit {
        return PluginError::LimitExceeded { limit: Limit::Memory, allowed: limits.memory_mib };
    }
    match error.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => PluginError::LimitExceeded { limit: Limit::Fuel, allowed: limits.fuel },
        Some(Trap::StackOverflow) => PluginError::LimitExceeded { limit: Limit::Stack, allowed: limits.stack_kib },
        Some(Trap::Interrupt) => PluginError::LimitExceeded { limit: Limit::Deadline, allowed: limits.deadline_ms },
        Some(trap) => PluginError::Trap(trap.to_string()),
        None => PluginError::Trap(format!("{error:#}")),
    }
}
