//! The one integration suite of `camcraft-plugin`: invented `plugin.json` texts in, a manifest or a named
//! refusal out; the approval hash and the grant record; the loss report.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-1-types.md); all fixtures are invented here.
//! Gate map: covers camcraft_plugin::{approval, entry, error, fields, formats, json_scan, limits, loss, manifest, schema, version}.

mod approval;
mod capabilities;
mod duplicates;
mod host_only;
mod limits;
mod loss;
mod manifest_ok;
mod refusals;
mod shape;
mod sniff;

use camcraft_plugin::{Manifest, PluginError, parse_manifest};
use serde_json::{Value, json};

/// A valid importer manifest, invented for the tests.
pub fn good() -> Value {
    json!({
        "id": "off-mesh",
        "name": "OFF mesh importer",
        "version": "1.2.3",
        "description": "Reads Object File Format meshes.",
        "min_host_version": "0.27.0",
        "capabilities": ["formats@0.1"],
        "runtime": {
            "module": "off_mesh.wasm",
            "entries": [{
                "name": "off",
                "kind": "importer",
                "extensions": ["off", "noff"],
                "formats": ["stl"],
                "label": "OFF mesh",
                "input_schema": {
                    "type": "object",
                    "properties": {
                        "scale": { "type": "number", "minimum": 0.001, "default": 1.0 },
                        "flip": { "type": "boolean" },
                        "units": { "enum": ["mm", "inch"] }
                    },
                    "required": ["scale"]
                },
                "slots": [{ "kind": "menu", "name": "File" }]
            }],
            "permissions": { "net": false, "input_folder": true }
        }
    })
}

pub fn parse(value: &Value) -> Result<Manifest, PluginError> {
    parse_manifest(value.to_string().as_bytes())
}

/// `good()` with one change at a JSON pointer (`/runtime/entries/0/kind`). `None` removes the field.
pub fn with(pointer: &str, new: Option<Value>) -> Value {
    let mut value = good();
    let (parent, key) = pointer.rsplit_once('/').expect("pointer has a parent");
    let target = value.pointer_mut(parent).expect("parent exists");
    match (target, new) {
        (Value::Object(map), Some(v)) => {
            map.insert(key.to_string(), v);
        }
        (Value::Object(map), None) => {
            map.remove(key);
        }
        (Value::Array(items), Some(v)) => items[key.parse::<usize>().expect("index")] = v,
        _ => panic!("cannot change {pointer}"),
    }
    value
}

/// The field that a refusal names.
pub fn refused_field(result: Result<Manifest, PluginError>) -> String {
    match result {
        Err(PluginError::InvalidManifest { field, .. }) => field,
        other => panic!("expected InvalidManifest, got {other:?}"),
    }
}
