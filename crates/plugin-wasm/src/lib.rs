//! camcraft-plugin-wasm - the WebAssembly host of CamCraft plugins. `run_importer` runs one approved
//! importer component of the `camcraft:plugin@0.1.0` world `importer-plugin` in wasmtime and gives back the
//! model bytes that it wrote, its loss report and its log. No WASI is linked; a component that imports
//! anything outside the WIT file (a socket, an HTTP or fetch interface included) is refused by name before
//! it runs. Each run has fuel, a memory limit, a deadline, a stack limit and a host-call count. Nothing here
//! touches a CamCraft document: the caller reads the model bytes through CamCraft's own import path.
//! On wasm32 the crate is empty: a browser build has no JIT compiler.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md), which has the shape of
//! SolidCraft's published plugin runtime (docs/plugin-runtime.md; MIT OR Apache-2.0); the wasmtime embedding
//! API (docs.wasmtime.dev). Written fresh.

#[cfg(not(target_arch = "wasm32"))]
mod native;

#[cfg(not(target_arch = "wasm32"))]
pub use native::{
    FileSource, ImportOutput, LogLevel, LogLine, MemorySource, RunControl, Source, check_component, run_importer,
};
