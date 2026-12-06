//! An example CamCraft importer plugin: it reads OFF (Object File Format) mesh text through the host's
//! `source` interface and gives the model to CamCraft as ASCII STL bytes through `model.write`. Colours and
//! normals have no place in an STL model; the loss report says which were dropped.
//! The plugin is a WebAssembly component of the `importer-plugin` world of CamCraft's
//! `crates/plugin/wit/plugin.wit` (camcraft:plugin@0.1.0). README.md has the build commands.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md); the OFF and STL formats from
//! their public descriptions. Written fresh for CamCraft.

pub mod off;
pub mod stl;

#[cfg(target_arch = "wasm32")]
mod guest;
