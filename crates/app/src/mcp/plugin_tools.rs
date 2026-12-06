//! The MCP plugin tools: list, check, install (or review with a dry run), approve and remove WebAssembly
//! importer plugins, and import a model with one. The tools call the same `plugin` functions as the
//! CLI; the import is one undo step of the `ImportModel` command, as `import_model` is.
//! Provenance: our own tool surface over `crate::plugin` (docs/decisions/4831-plugins-3-app.md).

use std::path::{Path, PathBuf};

use camcraft_plugin::LimitGrant;
use serde_json::{Map, Value, json};

use super::setup_tools::obj;
use super::tools::{Tool, opt_str, req_str};
use crate::plugin::{self, PluginImport};
use crate::script::Env;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "list_plugins",
        description: "The installed WebAssembly importer plugins in the user plugins folder (CAMCRAFT_PLUGINS, else the per-user data folder camcraft/plugins): id, name, version, entries with their file extensions, approved (true only for an approval of the exact bytes on disk) and hash: ok, stale (the package changed after its approval) or not approved. A folder that does not read lists its problem. Plugins run in the desktop app only.",
        schema: s_empty,
        run: list_plugins,
    },
    Tool {
        name: "check_plugin",
        description: "Check a plugin package folder (plugin.json and its WebAssembly component) without installing it: the review of its entries, file extensions, result formats, permissions, limits and its approval hash. The component is compiled and its imports checked; none of its code runs. A component that imports a network interface is refused.",
        schema: s_path,
        run: check_plugin,
    },
    Tool {
        name: "install_plugin",
        description: "Install a plugin package folder into the user plugins folder (folder only in v1; no zip). It copies plugin.json and the component, all or nothing. With dry_run: true it writes nothing and returns the review and the approval hash to show the user. A new plugin is off: it runs only after approve_plugin with that exact hash. An installed id is refused; remove_plugin it first.",
        schema: s_install,
        run: install_plugin,
    },
    Tool {
        name: "approve_plugin",
        description: "Approve an installed plugin for its exact hash (from install_plugin or check_plugin). Another hash is refused: the package changed, or the review was of other bytes. limits (fuel, memory_mib, deadline_ms, host_calls, stack_kib) and input_folder can only narrow what the manifest asks for. Writes the approval file <plugins>/.grants/<id>.json.",
        schema: s_approve,
        run: approve_plugin,
    },
    Tool {
        name: "remove_plugin",
        description: "Remove an installed plugin: its package folder and its approval.",
        schema: s_plugin,
        run: remove_plugin,
    },
    Tool {
        name: "import_with_plugin",
        description: "Import a model with an approved importer plugin: the plugin reads the file at path (its extension must be one that the entry lists) with the options object, and writes STL, OBJ, STEP or SolidCraft bytes. Their format, found by content, must be one that the entry declares. The bytes then go through the same import door and checks as import_model, and the model is added as one undo step (name, default the file's stem; a name in use is refused). Returns model, facets, format, the plugin's loss_report (what it did not carry over), its log and the import notes. An unapproved or changed plugin, a limit that the run went over and a mesh that the import refuses are refused by name.",
        schema: s_import,
        run: import_with_plugin,
    },
];

fn s_empty() -> Value {
    obj(json!({}), &[])
}

fn s_path() -> Value {
    obj(json!({ "path": { "type": "string", "description": "The plugin package folder." } }), &["path"])
}

fn s_install() -> Value {
    obj(
        json!({
            "path": { "type": "string", "description": "The plugin package folder." },
            "dry_run": { "type": "boolean", "description": "Review only: return the hash and write nothing (default false)." }
        }),
        &["path"],
    )
}

fn s_plugin() -> Value {
    obj(json!({ "plugin": { "type": "string", "description": "The plugin id." } }), &["plugin"])
}

fn s_approve() -> Value {
    let limit = |what: &str| json!({ "type": "integer", "minimum": 1, "description": what });
    obj(
        json!({
            "plugin": { "type": "string", "description": "The plugin id." },
            "hash": { "type": "string", "description": "The approval hash that the review showed (64 hex digits)." },
            "limits": { "type": "object", "additionalProperties": false, "properties": {
                "fuel": limit("WebAssembly fuel for one run."),
                "memory_mib": limit("Memory in MiB."),
                "deadline_ms": limit("Wall-clock time of one run in ms."),
                "host_calls": limit("Calls to the host in one run."),
                "stack_kib": limit("Stack in KiB.")
            }, "description": "Narrower limits than the manifest's (optional)." },
            "input_folder": { "type": "boolean", "description": "Let the plugin read files next to the chosen file; only when the manifest asks for it (default false)." }
        }),
        &["plugin", "hash"],
    )
}

fn s_import() -> Value {
    obj(
        json!({
            "plugin": { "type": "string", "description": "The plugin id." },
            "entry": { "type": "string", "description": "The importer entry name." },
            "path": { "type": "string", "description": "The file to import." },
            "options": { "type": "object", "description": "The entry's options (default {})." },
            "name": { "type": "string", "description": "The new model's name (default the file's stem)." }
        }),
        &["plugin", "entry", "path"],
    )
}

/// The plugins folder: the test hook's, else the process's.
fn folder(env: &Env) -> Result<PathBuf, String> {
    plugin::desktop_only()?;
    match &env.user_plugins {
        Some(dir) => Ok(dir.clone()),
        None => plugin::user_dir_or_refuse(),
    }
}

fn opt_bool(a: &Map<String, Value>, key: &str) -> Result<bool, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(other) => Err(format!("\"{key}\" must be true or false, got {other}")),
    }
}

fn list_plugins(env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    plugin::list(&folder(env)?)
}

fn check_plugin(_env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    plugin::check(Path::new(req_str(a, "path")?))
}

fn install_plugin(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    plugin::install(&folder(env)?, Path::new(req_str(a, "path")?), opt_bool(a, "dry_run")?)
}

fn approve_plugin(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let limits: LimitGrant = match a.get("limits") {
        None | Some(Value::Null) => LimitGrant::default(),
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("\"limits\": {e}"))?,
    };
    plugin::approve(&folder(env)?, req_str(a, "plugin")?, req_str(a, "hash")?, limits, opt_bool(a, "input_folder")?)
}

fn remove_plugin(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    plugin::remove(&folder(env)?, req_str(a, "plugin")?)
}

fn import_with_plugin(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let options = match a.get("options") {
        None | Some(Value::Null) => "{}".to_string(),
        Some(v @ Value::Object(_)) => v.to_string(),
        Some(other) => return Err(format!("\"options\" must be a JSON object, got {other}")),
    };
    let root = folder(env)?;
    let req = PluginImport {
        plugin: req_str(a, "plugin")?,
        entry: req_str(a, "entry")?,
        path: Path::new(req_str(a, "path")?),
        options: &options,
        name: opt_str(a, "name")?,
    };
    plugin::import_with_plugin(env, &root, &req)
}
