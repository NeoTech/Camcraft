//! The install review of a plugin package, as JSON: what the user approves. The approval hash, the
//! entries with their file extensions and result formats, the permissions and the limits. It is made
//! from the manifest alone, so a review runs no plugin code.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md); the review fields follow the
//! manifest fields of docs/decisions/4831-plugins-1-types.md.

use crate::{Drawable, Limits, Package};
use serde_json::{Value, json};

/// The review of `package`. `left_out` names the files of the source folder that an install does not copy.
pub fn review(package: &Package, left_out: &[String]) -> Value {
    let m = &package.manifest;
    let entries: Vec<Value> = m
        .runtime
        .entries
        .iter()
        .map(|e| {
            let mut row = json!({
                "name": e.name,
                "kind": e.kind.name(),
                "label": m.label_of(e),
                "extensions": e.extensions,
                "formats": e.formats.iter().map(|f| f.name()).collect::<Vec<_>>(),
                "file_first": e.file_first,
            });
            if let Drawable::No(why) = &e.drawable {
                row["options_form"] = json!(format!("not drawn: {why}"));
            }
            row
        })
        .collect();
    let mut out = json!({
        "id": m.id,
        "name": m.name,
        "version": m.version.to_string(),
        "description": m.description,
        "hash": package.hash(),
        "module": m.runtime.module,
        "component_bytes": package.component_bytes().len(),
        "capabilities": m.granted_capabilities().iter().map(ToString::to_string).collect::<Vec<_>>(),
        "entries": entries,
        "permissions": { "network": false, "input_folder": m.runtime.permissions.input_folder },
        "limits": review_limits(&m.runtime.limits),
    });
    if let Some(min) = m.min_host_version {
        out["min_host_version"] = json!(min.to_string());
    }
    if !left_out.is_empty() {
        out["not_copied"] = json!(left_out);
    }
    out
}

/// The five run limits by their manifest names.
pub fn review_limits(limits: &Limits) -> Value {
    let mut out = serde_json::Map::new();
    for limit in Limits::RUN {
        out.insert(limit.name().to_string(), json!(limits.get(limit).unwrap_or(0)));
    }
    Value::Object(out)
}
