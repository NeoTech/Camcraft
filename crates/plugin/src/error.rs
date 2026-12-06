//! The one error type of the plugin system, and the names of the run limits.
//! Provenance: CamCraft's own plugin design (docs/decisions/4831-plugins-1-types.md); the shape mirrors the
//! `plugin-error` variant of SolidCraft's published plugin documentation (MIT OR Apache-2.0), written fresh.

use std::fmt;

/// A limit that a plugin package or a plugin run must stay inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Limit {
    /// WebAssembly fuel units for one run.
    Fuel,
    /// Linear memory of the component, in MiB.
    Memory,
    /// Wall-clock time of one run, in milliseconds.
    Deadline,
    /// Calls from the plugin to the host in one run.
    HostCalls,
    /// The WebAssembly stack, in KiB.
    Stack,
    /// Size of the component file, in bytes.
    ComponentSize,
    /// Size of a JSON text that goes in or out of a run, in bytes.
    JsonSize,
    /// Size of `plugin.json`, in bytes.
    ManifestSize,
    /// Size of one `source.read` or `model.write` chunk, in bytes.
    ChunkSize,
    /// Size of all the model bytes that one run writes, in bytes.
    ModelSize,
    /// Number of items in one loss report.
    LossItems,
}

impl Limit {
    /// The name in the manifest's `runtime.limits` object, or in the text of a refusal.
    pub fn name(self) -> &'static str {
        match self {
            Limit::Fuel => "fuel",
            Limit::Memory => "memory_mib",
            Limit::Deadline => "deadline_ms",
            Limit::HostCalls => "host_calls",
            Limit::Stack => "stack_kib",
            Limit::ComponentSize => "component bytes",
            Limit::JsonSize => "JSON bytes",
            Limit::ManifestSize => "manifest bytes",
            Limit::ChunkSize => "chunk bytes",
            Limit::ModelSize => "model bytes",
            Limit::LossItems => "loss report items",
        }
    }
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Why a plugin package was refused or a plugin run stopped. Each text is plain English for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PluginError {
    /// The plugin asked for something that it was not given (an approval, a network, a file).
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    /// A field of `plugin.json` is wrong. `field` is its path, for example `runtime.entries[0].kind`.
    #[error("plugin.json is not valid: {field}: {why}")]
    InvalidManifest { field: String, why: String },
    /// The input of a run (the file, the options, the result of the plugin) is wrong.
    #[error("the input is not valid: {0}")]
    InvalidInput(String),
    /// A run went past one of its limits. `allowed` is the limit that applied.
    #[error("limit exceeded: {limit} {allowed}")]
    LimitExceeded { limit: Limit, allowed: u64 },
    /// A manifest or a grant asks for more than is allowed.
    #[error("{limit} {requested} is more than the allowed {allowed}")]
    OverCeiling { limit: Limit, requested: u64, allowed: u64 },
    /// The plugin code stopped with a WebAssembly trap.
    #[error("the plugin stopped with an error: {0}")]
    Trap(String),
    /// The user or the host stopped the run.
    #[error("the run was cancelled")]
    Cancelled,
    /// The plugin needs something that this CamCraft version does not have.
    #[error("not supported: {0}")]
    Unsupported(String),
    /// The plugin ran, but it could not import the file.
    #[error("the import failed: {0}")]
    ImportFailed(String),
}

impl PluginError {
    /// A refusal of one manifest field.
    pub fn manifest(field: impl Into<String>, why: impl Into<String>) -> PluginError {
        PluginError::InvalidManifest { field: field.into(), why: why.into() }
    }
}
