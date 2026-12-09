//! The check of a component's imports and exports by name, before it is linked: only the interfaces of
//! the `importer-plugin` world (types, log, control, clock, source, model). A network interface (wasi:sockets, wasi:http, a fetch) is refused as a
//! permission; any other unknown import is refused as not supported. Nothing of WASI is linked.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md); the component model's
//! import names (github.com/WebAssembly/component-model, Explainer.md). Written fresh.

use camcraft_plugin::{IMPORTER_EXPORT, IMPORTER_IMPORTS, PluginError};
use wasmtime::Engine;
use wasmtime::component::Component;

/// True for an import name that reaches a network.
fn is_network(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("wasi:sockets") || lower.starts_with("wasi:http") || lower.contains("fetch")
}

/// Refuses each import that is not one of `IMPORTER_IMPORTS`, and a component that does not export
/// `IMPORTER_EXPORT`.
pub(crate) fn check(engine: &Engine, component: &Component) -> Result<(), PluginError> {
    let ty = component.component_type();
    for (name, _) in ty.imports(engine) {
        if IMPORTER_IMPORTS.contains(&name) {
            continue;
        }
        if is_network(name) {
            return Err(PluginError::PermissionDenied(format!(
                "the plugin imports `{name}`, a network interface; a plugin never gets network access"
            )));
        }
        return Err(PluginError::Unsupported(format!(
            "the plugin imports `{name}`, which is not part of camcraft:plugin@0.1.0"
        )));
    }
    if !ty.exports(engine).any(|(name, _)| name == IMPORTER_EXPORT) {
        return Err(PluginError::Unsupported(format!("the plugin does not export `{IMPORTER_EXPORT}`")));
    }
    Ok(())
}
