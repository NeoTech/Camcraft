//! The operation fields that the kind catalog lists by hand: keys that the
//! saved parameters skip at their default (#3153, #5172).
//! Provenance: our own MCP view of the operation parameters.

use serde_json::{json, Value};

/// Add each `(name, type, default)` of `extra` that `fields` does not list
/// yet, and keep `fields` sorted by name when one was added.
pub(super) fn push_missing_fields(fields: &mut Vec<Value>, extra: &[(&str, &str, Value)]) {
    let mut added = false;
    for (name, ty, default) in extra {
        if !fields.iter().any(|f| f["name"] == *name) {
            fields.push(json!({ "name": name, "type": ty, "default": default }));
            added = true;
        }
    }
    if added {
        fields.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    }
}
