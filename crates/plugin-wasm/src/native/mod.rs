//! The native host: the wasmtime bindings of the WIT file, the run, the host functions and the limits.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md); wasmtime's component
//! `bindgen!` macro (docs.rs/wasmtime). Written fresh.

mod host;
mod host_io;
mod imports;
mod interrupt;
mod output;
mod paths;
mod run;
mod source;

pub use output::{ImportOutput, LogLevel, LogLine};
pub use run::{RunControl, check_component, run_importer};
pub use source::{FileSource, MemorySource, Source};

/// The generated bindings of `crates/plugin/wit/plugin.wit`, world `importer-plugin`. Each host function
/// can trap, so that the host-call count and the deadline can stop a run.
mod bindings {
    wasmtime::component::bindgen!({
        path: "../plugin/wit",
        world: "importer-plugin",
        imports: { default: trappable },
    });
}
