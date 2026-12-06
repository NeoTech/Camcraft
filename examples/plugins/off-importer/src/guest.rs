//! The guest side: the bindings of the WIT file, and the `importer.import-file` export.
//! Provenance: wit-bindgen's `generate!` macro (docs.rs/wit-bindgen) over crates/plugin/wit. Written fresh.

wit_bindgen::generate!({ world: "importer-plugin", path: "../../../crates/plugin/wit" });

use camcraft::plugin::log::Level;
use camcraft::plugin::source::FileInfo;
use camcraft::plugin::types::{FieldFailure, PluginError};
use camcraft::plugin::{control, log, model, source};
use exports::camcraft::plugin::importer::Guest;
use serde_json::{Value, json};

use crate::{off, stl};

/// The largest OFF file that this plugin reads: its memory limit is 256 MiB.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// The largest chunk of one host call.
const CHUNK: u32 = 1024 * 1024;

struct OffImporter;

fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.into() })
}

impl Guest for OffImporter {
    fn import_file(entry: String, file: FileInfo, options: String) -> Result<String, PluginError> {
        if entry != "off" {
            return Err(PluginError::Unsupported(format!("this plugin has no entry `{entry}`")));
        }
        let scale = scale(&options)?;
        let bytes = read_all(file.size)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| invalid("file", "an OFF file is text, and this file is not"))?;
        control::progress(0.3, "reading the OFF mesh");
        let mesh = off::read(text, scale).map_err(|r| invalid(&r.field, r.reason))?;
        if mesh.triangles.is_empty() {
            return Err(invalid("faces", "the file has no faces"));
        }
        if control::cancelled() {
            return Err(PluginError::Cancelled);
        }
        let (stl_text, left_out) = stl::write(&mesh, &solid_name(&file.name));
        if left_out == mesh.triangles.len() {
            return Err(invalid("faces", "each face has no area"));
        }
        control::progress(0.7, "writing the STL model");
        for chunk in stl_text.as_bytes().chunks(CHUNK as usize) {
            model::write(chunk)?;
        }
        log::log(
            Level::Info,
            &format!("{}: {} vertices, {} triangles", file.name, mesh.vertices.len(), mesh.triangles.len() - left_out),
        );
        control::progress(1.0, "done");
        Ok(report(&mesh, left_out).to_string())
    }
}

/// The `scale` option: a number over 0, 1 when it is not given.
fn scale(options: &str) -> Result<f64, PluginError> {
    let value: Value = serde_json::from_str(options).map_err(|_| invalid("options", "the options are not JSON"))?;
    match value.get("scale") {
        None | Some(Value::Null) => Ok(1.0),
        Some(v) => match v.as_f64() {
            Some(s) if s.is_finite() && s > 0.0 => Ok(s),
            _ => Err(invalid("options.scale", "must be a number over 0")),
        },
    }
}

/// The whole input file, read in chunks.
fn read_all(size: u64) -> Result<Vec<u8>, PluginError> {
    if size > MAX_FILE_BYTES {
        return Err(PluginError::Unsupported(format!("the file has {size} bytes; this plugin reads at most {MAX_FILE_BYTES}")));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    loop {
        let part = source::read("", bytes.len() as u64, CHUNK)?;
        if part.is_empty() {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&part);
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(PluginError::Unsupported("the file grew while it was read".into()));
        }
    }
}

/// The STL `solid` name: the file's stem, with only letters, digits, `-` and `_`.
fn solid_name(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    let name: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    if name.is_empty() { "off".into() } else { name }
}

/// The loss report: what an STL model cannot hold.
fn report(mesh: &off::Mesh, left_out: usize) -> Value {
    let mut items = Vec::new();
    let mut item = |severity: &str, title: &str, subject: &str, message: String, code: &str| {
        items.push(json!({ "severity": severity, "title": title, "subject": subject, "message": message, "code": code }));
    };
    if mesh.vertex_colours > 0 {
        item("dropped", "Vertex colours", "vertices", format!("{} vertex colours were not carried over: an STL model has no colours", mesh.vertex_colours), "vertex-colour");
    }
    if mesh.face_colours > 0 {
        item("dropped", "Face colours", "faces", format!("{} face colours were not carried over: an STL model has no colours", mesh.face_colours), "face-colour");
    }
    if mesh.vertex_normals > 0 {
        item("dropped", "Vertex normals", "vertices", format!("{} vertex normals were not carried over: each STL facet gets the normal of its plane", mesh.vertex_normals), "vertex-normal");
    }
    if left_out > 0 {
        item("dropped", "Faces with no area", "faces", format!("{left_out} triangles with no area were left out"), "no-area");
    }
    if mesh.polygons > 0 {
        item("info", "Polygons", "faces", format!("{} faces with more than 3 vertices became triangles, as a fan from their first vertex", mesh.polygons), "fan");
    }
    let summary = if items.iter().any(|i| i["severity"] == "dropped") {
        "the mesh was carried over; colours, normals or faces with no area were dropped"
    } else {
        "the mesh was carried over in full"
    };
    json!({
        "summary": summary,
        "items": items,
        "details": { "vertices": mesh.vertices.len(), "triangles": mesh.triangles.len() - left_out, "polygons": mesh.polygons },
    })
}

export!(OffImporter);
