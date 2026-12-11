//! #6548: a stated level link `clearance` on a 2D Contour. A new Contour starts on `Auto`,
//! and the file leaves out `Clearance` (the file default, which every older file reads), so
//! the typed round trip of a patch drops the word and the patch check would call it an
//! unknown field. It is a known field: the choice stays Clearance, as the user stated it.
//! Provenance: our own MCP patch check (`edit.rs`); no vendor material.

use serde_json::{Map, Value, json};

/// Keep `links.level: "clearance"` of a 2D Contour patch in the typed round trip `back`.
pub(super) fn keep_clearance(key: &str, patch: &Map<String, Value>, back: &mut Map<String, Value>) {
    let stated = patch.get("links").and_then(Value::as_object).and_then(|l| l.get("level"));
    if key != "contour" || stated != Some(&json!("clearance")) {
        return;
    }
    let mut links = back.get("links").and_then(Value::as_object).cloned().unwrap_or_default();
    links.entry("level").or_insert_with(|| json!("clearance"));
    back.insert("links".into(), Value::Object(links));
}
