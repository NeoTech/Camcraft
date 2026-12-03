//! The MCP tools for model groups (#4579): create, rename and delete a
//! group, add models to it or remove them, and list the groups. Each
//! change runs the undoable command the app issues, so one `undo`
//! reverts it and every refusal the command makes comes back as its text.
//!
//! Provenance: our own tool surface over this repo's command layer.

use serde_json::{json, Map, Value};

use super::tools::{req_str, Tool};
use crate::commands::{AddModelsToGroup, CreateModelGroup, DeleteModelGroup, RemoveModelsFromGroup, RenameModelGroup};
use crate::model;
use crate::model_group::{group_of, groups};
use crate::script::Env;

pub(super) const TOOLS: &[Tool] = &[
    Tool { name: "create_model_group", description: "Make a named model group: a set of the document's models (parts) that later work treats as one unit. members (optional) are model names, in group order; a model is in one group at most, a fixture or a group is never a member, and groups do not nest. A name that another entity has is refused. Answers with the group. One undo step.", schema: s_create, run: create_model_group },
    Tool { name: "rename_model_group", description: "Give a model group a new name. Its members stay. A name that another entity has is refused. One undo step.", schema: s_rename, run: rename_model_group },
    Tool { name: "delete_model_group", description: "Delete a model group. Its models stay in the document, ungrouped; undo brings the group back with the same members. One undo step.", schema: s_name, run: delete_model_group },
    Tool { name: "add_models_to_group", description: "Add models to the end of a model group's member list. Each must be a model of the document, not a fixture, and in no group yet. One undo step.", schema: s_models, run: add_models_to_group },
    Tool { name: "remove_models_from_group", description: "Take models out of a model group. Each must be a member of that group; the models stay in the document, ungrouped. One undo step.", schema: s_models, run: remove_models_from_group },
    Tool { name: "list_model_groups", description: "Every model group of the document, by name, with its member models in group order. Deleting a model takes it out of its group.", schema: s_empty, run: list_model_groups },
];

fn group_view(name: &str, members: &[String]) -> Value {
    json!({ "name": name, "members": members })
}

fn answer(env: &Env, key: &str) -> Result<Value, String> {
    let def = model::find_by_name(&env.world, key)
        .and_then(|e| group_of(&env.world, &e))
        .ok_or_else(|| format!("no model group named '{key}'"))?;
    Ok(group_view(key, &def.members))
}

/// A list of model names under `key`: `None` when absent and not required.
fn names(a: &Map<String, Value>, key: &str, required: bool) -> Result<Vec<String>, String> {
    match a.get(key) {
        None | Some(Value::Null) if required => Err(format!("\"{key}\" is required: an array of model names")),
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(list)) => list
            .iter()
            .map(|v| v.as_str().map(str::to_owned).ok_or_else(|| format!("\"{key}\" must be model names")))
            .collect(),
        Some(_) => Err(format!("\"{key}\" must be an array of model names")),
    }
}

fn create_model_group(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "name")?;
    let members = names(a, "members", false)?;
    let cmd = CreateModelGroup::new(&env.world, name, &members).map_err(|e| e.to_string())?;
    let key = cmd.name().to_owned();
    env.history.execute(&env.world, cmd);
    answer(env, &key)
}

fn rename_model_group(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let from = req_str(a, "name")?;
    let to = req_str(a, "new_name")?;
    let cmd = RenameModelGroup::new(&env.world, from, to).map_err(|e| e.to_string())?;
    let key = cmd.to().to_owned();
    env.history.execute(&env.world, cmd);
    answer(env, &key)
}

fn delete_model_group(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = req_str(a, "name")?.to_owned();
    let cmd = DeleteModelGroup::new(&env.world, &key).map_err(|e| e.to_string())?;
    let ungrouped = cmd.members().to_vec();
    env.history.execute(&env.world, cmd);
    Ok(json!({ "deleted": key, "ungrouped": ungrouped }))
}

fn add_models_to_group(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = req_str(a, "name")?.to_owned();
    let models = names(a, "models", true)?;
    let cmd = AddModelsToGroup::new(&env.world, &key, &models).map_err(|e| e.to_string())?;
    env.history.execute(&env.world, cmd);
    answer(env, &key)
}

fn remove_models_from_group(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = req_str(a, "name")?.to_owned();
    let models = names(a, "models", true)?;
    let cmd = RemoveModelsFromGroup::new(&env.world, &key, &models).map_err(|e| e.to_string())?;
    env.history.execute(&env.world, cmd);
    answer(env, &key)
}

fn list_model_groups(env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    let rows: Vec<Value> = groups(&env.world).iter().map(|(n, g)| group_view(n, &g.members)).collect();
    Ok(json!({ "groups": rows }))
}

fn obj(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

fn s_group_name() -> Value {
    json!({ "type": "string", "description": "The model group's name." })
}

fn s_model_list() -> Value {
    json!({ "type": "array", "items": { "type": "string" }, "description": "Model names, in group order." })
}

fn s_create() -> Value {
    obj(json!({ "name": s_group_name(), "members": s_model_list() }), &["name"])
}

fn s_rename() -> Value {
    obj(json!({ "name": s_group_name(), "new_name": { "type": "string", "description": "The new name." } }), &["name", "new_name"])
}

fn s_name() -> Value {
    obj(json!({ "name": s_group_name() }), &["name"])
}

fn s_models() -> Value {
    obj(json!({ "name": s_group_name(), "models": s_model_list() }), &["name", "models"])
}

fn s_empty() -> Value {
    obj(json!({}), &[])
}
