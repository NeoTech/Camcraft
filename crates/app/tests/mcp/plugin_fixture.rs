//! The plugin test packages: an invented `plugin.json` and a hand-written importer component that
//! writes given model bytes, compiled at test time from the component template of camcraft-plugin-wasm's
//! tests (a recorded `.wat` text; no `.wasm` file is kept).
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md); all fixtures are invented here.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

const TEMPLATE: &str = include_str!("../../../plugin-wasm/tests/runtime/importer.wat");
/// Where the component keeps its result, its loss report and the model bytes in its memory. The
/// template's allocator starts at 196608, so a model fits below that.
const RESULT_AT: u32 = 1024;
const REPORT_AT: u32 = 2048;
const MODEL_AT: u32 = 8192;

/// The plugin id of the test packages.
pub const ID: &str = "test-mesh";
/// The loss report of the test importer.
pub const REPORT: &str = r#"{"summary":"face colours were dropped","items":[{"severity":"dropped","title":"Colour","subject":"faces","message":"6 face colours were not carried over","code":"colour"}]}"#;

/// A data segment of `bytes` at `at`, each byte as a hex escape.
fn data(at: u32, bytes: &[u8]) -> String {
    let text: String = bytes.iter().map(|b| format!("\\{b:02x}")).collect();
    format!("(data (i32.const {at}) \"{text}\")\n")
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// A component from the template with more module fields and a body.
pub fn component(module: &str, body: &str) -> Vec<u8> {
    let text = TEMPLATE.replacen(";; @IMPORTS@", "", 1).replacen(";; @MODULE@", module, 1).replacen(";; @BODY@", body, 1);
    match wat::parse_str(text) {
        Ok(bytes) => bytes,
        Err(e) => panic!("the fixture does not compile: {e}"),
    }
}

/// An importer that writes `model` through `model.write` and returns `REPORT`. `more` adds module fields.
pub fn writes_with(model: &[u8], more: &str) -> Vec<u8> {
    assert!(MODEL_AT as usize + model.len() < 196_608, "the test model is too large for the fixture");
    let mut module = data(RESULT_AT, &words(&[0, REPORT_AT, REPORT.len() as u32]));
    module.push_str(&data(REPORT_AT, REPORT.as_bytes()));
    module.push_str(&data(MODEL_AT, model));
    module.push_str(more);
    let body = format!(
        "(call $write (i32.const {MODEL_AT}) (i32.const {}) (i32.const 600)) \
         (if (i32.load8_u (i32.const 600)) (then unreachable)) (i32.const {RESULT_AT})",
        model.len()
    );
    component(&module, &body)
}

/// An importer that writes `model` and returns `REPORT`.
pub fn writes(model: &[u8]) -> Vec<u8> {
    writes_with(model, "")
}

/// An invented importer manifest: the entry `mesh` reads `.tmesh` files and declares `formats`.
pub fn manifest(formats: &[&str]) -> Value {
    json!({
        "id": ID,
        "name": "Test mesh importer",
        "version": "0.1.0",
        "capabilities": ["formats@0.1"],
        "runtime": {
            "module": "test_mesh.wasm",
            "entries": [{ "name": "mesh", "kind": "importer", "extensions": ["tmesh"], "formats": formats }]
        }
    })
}

/// Writes a package folder `dir` with this manifest and component, and a README that an install leaves.
pub fn package(dir: &Path, manifest: &Value, component: &[u8]) -> PathBuf {
    std::fs::create_dir_all(dir).expect("package folder");
    std::fs::write(dir.join("plugin.json"), manifest.to_string()).expect("plugin.json");
    std::fs::write(dir.join("test_mesh.wasm"), component).expect("component");
    std::fs::write(dir.join("README.md"), "a test package\n").expect("readme");
    dir.to_path_buf()
}

/// The test file that the importer "reads": `part.tmesh` in `dir`.
pub fn mesh_file(dir: &Path) -> PathBuf {
    let path = dir.join("part.tmesh");
    std::fs::write(&path, "TMESH 1\n").expect("mesh file");
    path
}

/// The bytes of the 40 x 40 x 15 box STL of the MCP suite (twelve facets).
pub fn box_stl(dir: &Path) -> Vec<u8> {
    let path = dir.join("box.stl");
    super::write_box_stl(&path);
    std::fs::read(path).expect("box stl")
}
