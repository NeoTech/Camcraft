//! The one integration suite of `camcraft-plugin-wasm`: hand-written importer components (compiled from
//! `importer.wat` at test time) run under an approval, and each limit stops a run with its own refusal.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md); all fixtures are invented here.
//! Gate map: covers camcraft_plugin_wasm::native::{run, host, host_io, imports, interrupt, output, paths, source}.
#![cfg(not(target_arch = "wasm32"))]

mod good;
mod limits;
mod output;
mod refusals;
mod source;

use camcraft_plugin::{Grant, Package, PluginError};
use camcraft_plugin_wasm::{ImportOutput, MemorySource, RunControl, run_importer};
use serde_json::{Value, json};

const TEMPLATE: &str = include_str!("importer.wat");

/// Where the fixtures keep their data in the guest memory.
pub const RESULT_AT: u32 = 1024;
pub const REPORT_AT: u32 = 2240;
pub const MODEL_AT: u32 = 3000;
/// The model bytes of the good importer: a small ASCII STL text.
pub const MODEL: &[u8] = b"solid t\nendsolid t\n";
/// The loss report of the good importer.
pub const REPORT: &str = r#"{"summary":"colours were not carried over"}"#;

/// A data segment of `bytes` at `at`, each byte as a hex escape.
pub fn data(at: u32, bytes: &[u8]) -> String {
    let text: String = bytes.iter().map(|b| format!("\\{b:02x}")).collect();
    format!("(data (i32.const {at}) \"{text}\")\n")
}

/// The little-endian bytes of `words`.
pub fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// The data of an ok result whose loss report is `report`, and the model bytes.
pub fn ok_data(report: &str) -> String {
    let mut out = data(RESULT_AT, &words(&[0, REPORT_AT, report.len() as u32]));
    out.push_str(&data(REPORT_AT, report.as_bytes()));
    out.push_str(&data(MODEL_AT, MODEL));
    out
}

/// The data of the good importer.
pub fn good_data() -> String {
    ok_data(REPORT)
}

/// Writes the model bytes; traps when the host refuses them.
pub const WRITE_MODEL: &str = r#"
      (call $write (i32.const 3000) (i32.const 19) (i32.const 600))
      (if (i32.load8_u (i32.const 600)) (then unreachable))
"#;

/// Reads 4 bytes of the file and logs them, logs the file name, sets the progress, writes the model and
/// returns the ok result.
pub const GOOD_BODY: &str = r#"
      (call $read (i32.const 0) (i32.const 0) (i64.const 0) (i32.const 4) (i32.const 512))
      (if (i32.load8_u (i32.const 512)) (then unreachable))
      (call $log (i32.const 1) (i32.load (i32.const 516)) (i32.load (i32.const 520)))
      (call $log (i32.const 0) (local.get $name) (local.get $name-len))
      (call $progress (f32.const 1) (i32.const 3000) (i32.const 5))
      (call $write (i32.const 3000) (i32.const 19) (i32.const 600))
      (if (i32.load8_u (i32.const 600)) (then unreachable))
      (i32.const 1024)
"#;

/// A component from the template with more imports, more module fields and a body.
pub fn component(imports: &str, module: &str, body: &str) -> Vec<u8> {
    let text = TEMPLATE
        .replacen(";; @IMPORTS@", imports, 1)
        .replacen(";; @MODULE@", module, 1)
        .replacen(";; @BODY@", body, 1);
    match wat::parse_str(text) {
        Ok(bytes) => bytes,
        Err(e) => panic!("the fixture does not compile: {e}"),
    }
}

/// An invented importer manifest with these limits and permissions.
pub fn manifest_with(limits: Value, permissions: Value) -> Vec<u8> {
    json!({
        "id": "test-mesh",
        "name": "Test mesh importer",
        "version": "0.1.0",
        "capabilities": ["formats@0.1"],
        "runtime": {
            "module": "test_mesh.wasm",
            "entries": [{ "name": "mesh", "kind": "importer", "extensions": ["tmesh"], "formats": ["stl"] }],
            "limits": limits,
            "permissions": permissions
        }
    })
    .to_string()
    .into_bytes()
}

/// An invented importer manifest with these limits.
pub fn manifest(limits: Value) -> Vec<u8> {
    manifest_with(limits, json!({}))
}

/// An approved package of this component with these manifest limits.
pub fn approved(limits: Value, component: Vec<u8>) -> (Package, Grant) {
    let package = Package::new(manifest(limits), component).expect("package");
    let grant = Grant::approve(&package);
    (package, grant)
}

/// The file `part.tmesh` with the bytes `MESH-FILE`.
pub fn mesh_file() -> Box<MemorySource> {
    Box::new(MemorySource::new("part.tmesh", b"MESH-FILE".to_vec()))
}

/// Runs the entry `mesh` on `part.tmesh` with `{}`.
pub fn run(package: &Package, grant: &Grant) -> Result<ImportOutput, PluginError> {
    run_importer(package, grant, mesh_file(), "mesh", "{}", &RunControl::default())
}

/// A component with this body, the good data and no more imports.
pub fn with_body(body: &str) -> Vec<u8> {
    component("", &good_data(), body)
}
