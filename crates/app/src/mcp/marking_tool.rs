//! The MCP tool for a jet op's marking pass (#1447):
//! `set_operation_marking` runs the undoable `SetOperationMarking`, so one
//! `undo` reverts it and each refusal of the command comes back as its
//! text. It answers with the setup's operations in THE program order
//! (`setup::operation_order`), the marking passes first.
//!
//! Provenance: our own tool surface over this repo's command layer.

use super::edit::find_op;
use super::tools::{req_str, Tool};
use crate::commands::SetOperationMarking;
use crate::model;
use crate::program_entry;
use crate::script::Env;

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[
    Tool { name: "set_operation_marking", description: "Flag a Laser Profile, Plasma Profile or Waterjet Profile operation as a marking pass (marking: true), or clear the flag. A marking pass runs before every other operation of its setup, so the sheet is marked while it is still whole; its place in the list is kept for when the flag is cleared. Refused by name, changing nothing: another kind, or a flag the operation already has. Saved with the project; get_job shows it on each operation as marking. reorder_operation refuses by name a move past a marking pass of the same setup, which would change nothing that runs. Answers with that setup's operations in program order. One undo step.", schema: s_marking, run: set_operation_marking },
];

fn set_operation_marking(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = find_op(env, req_str(a, "name")?)?;
    let marking = match a.get("marking") {
        Some(Value::Bool(b)) => *b,
        _ => return Err("\"marking\" must be true or false".into()),
    };
    let cmd = SetOperationMarking::new(env.session.world(), &key, marking).map_err(|e| e.to_string())?;
    env.session.execute(cmd);
    let w = env.session.world();
    let e = model::find_by_name(w, &key).ok_or_else(|| format!("no operation named '{key}'"))?;
    let setup = program_entry::effective_setup(w, &e);
    let order: Vec<Value> = crate::setup::operation_order(w)
        .into_iter()
        .filter(|(_, o)| program_entry::effective_setup(w, o) == setup)
        .map(|(k, o)| json!({ "key": k, "name": model::operation_label(w, &k, &o), "marking": model::operation_meta_of(w, &o).marking }))
        .collect();
    Ok(json!({ "operation": key, "marking": marking, "setup": setup, "order": order }))
}

fn s_marking() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string", "description": "Operation name (key or display name)." },
            "marking": { "type": "boolean", "description": "true makes it a marking pass, run before the cuts of its setup; false clears the flag." }
        },
        "required": ["name", "marking"],
        "additionalProperties": false
    })
}
