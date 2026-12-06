//! The import of a model through an approved importer plugin. The plugin reads the chosen file and writes
//! model bytes; the host finds their format by content, refuses a format that the entry does not declare,
//! and then reads the bytes through the same `ImportModel::from_bytes_in` door and import gate as a
//! built-in import. The model lands as one undo step of `History::execute`. A plugin can never put a
//! model into the document that the built-in import would refuse.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md); the import path of
//! `commands::import_model` (#31, the bytes door).

use std::path::Path;

use serde_json::Value;

use super::desktop_only;
use crate::script::Env;

/// One import with a plugin: the plugin id, the entry name, the file, the options (one JSON object as
/// text) and the model name (`None`: the file's stem). The browser build refuses before it reads them.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) struct PluginImport<'a> {
    pub plugin: &'a str,
    pub entry: &'a str,
    pub path: &'a Path,
    pub options: &'a str,
    pub name: Option<&'a str>,
}

/// Runs `req` against the installed plugins in `root` and adds the model to the document of `env`.
/// Returns the model, its facet count, the format, the plugin's loss report, its log and the import notes.
pub(crate) fn import_with_plugin(env: &mut Env, root: &Path, req: &PluginImport<'_>) -> Result<Value, String> {
    desktop_only()?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::import(env, root, req)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (env, root, req);
        Err(super::DESKTOP_ONLY.to_string())
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use camcraft_plugin::{ModelFormat, PluginError};
    use camcraft_plugin_wasm::{FileSource, LogLevel, RunControl, run_importer};
    use serde_json::{Value, json};
    use std::path::Path;

    use super::PluginImport;
    use crate::commands::ImportModel;
    use crate::geometry::import::MAX_FILE_BYTES;
    use crate::model;
    use camcraft_plugin::read_grant;
    use crate::plugin::manage::installed;
    use crate::plugin::refusal;
    use crate::script::Env;

    pub(super) fn import(env: &mut Env, root: &Path, req: &PluginImport<'_>) -> Result<Value, String> {
        let id = req.plugin;
        let package = installed(root, id)?;
        let grant = read_grant(root, id)?.ok_or_else(|| {
            refusal(PluginError::PermissionDenied(format!(
                "the plugin `{id}` is not approved; approve its exact hash first (approve_plugin, or camcraft-cli plugin approve)"
            )))
        })?;
        let entry = package
            .manifest
            .entry(req.entry)
            .ok_or_else(|| format!("the plugin `{id}` has no entry `{}`", req.entry))?;
        let extension = req.path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
        if !entry.extensions.contains(&extension) {
            return Err(format!(
                "the entry `{}` reads .{} files, not {}",
                entry.name,
                entry.extensions.join(", ."),
                req.path.display()
            ));
        }
        let name = model_name(env, req)?;
        let size = std::fs::metadata(req.path).map_err(|e| format!("cannot read {}: {e}", req.path.display()))?.len();
        if size > MAX_FILE_BYTES {
            return Err(format!("{} has {size} bytes; the import limit is {MAX_FILE_BYTES}", req.path.display()));
        }
        let source = FileSource::new(req.path).map_err(|e| format!("cannot read {}: {e}", req.path.display()))?;
        let control = RunControl::default();
        let output = run_importer(&package, &grant, Box::new(source), req.entry, req.options, &control).map_err(refusal)?;
        let format = ModelFormat::sniff(&output.model).ok_or_else(|| {
            format!(
                "the plugin `{id}` wrote bytes in no format that CamCraft reads ({}); nothing was imported",
                ModelFormat::names()
            )
        })?;
        if !entry.formats.contains(&format) {
            let declared: Vec<&str> = entry.formats.iter().map(|f| f.name()).collect();
            return Err(format!(
                "the plugin `{id}` wrote {format} bytes, but its entry `{}` declares only {}; nothing was imported",
                entry.name,
                declared.join(", ")
            ));
        }
        // The built-in bytes door: the same format laws, size cap, finite-mesh gate and facet cap.
        let cmd = ImportModel::from_bytes_in(&format!("model.{format}"), &output.model, None, None)
            .map_err(|e| format!("the model that the plugin `{id}` wrote is refused: {e}"))?
            .renamed(&name);
        let notes = cmd.notes.clone();
        env.history.execute(&env.world, cmd);
        let entity = model::find_by_name(&env.world, &name);
        let facets = entity.and_then(|e| model::facets_of(&env.world, &e)).map_or(0, |a| a.len());
        let log: Vec<Value> = output.log.iter().map(|l| json!({ "level": level(l.level), "text": l.text })).collect();
        let mut out = json!({
            "model": name,
            "facets": facets,
            "plugin": id,
            "version": package.manifest.version.to_string(),
            "entry": entry.name,
            "format": format.name(),
            "loss_report": output.loss_report,
            "log": log,
        });
        if let Some((e, chord)) = entity.and_then(|e| crate::model_fidelity::chord_of(&env.world, &e).map(|c| (e, c))) {
            out["reduced_fidelity"] = crate::mesh_open::facts(&env.world, &e, chord);
        }
        if !notes.is_empty() {
            out["notes"] = json!(notes);
        }
        Ok(out)
    }

    /// The name of the new model: the given one, or the file's stem. A name that the document uses is
    /// refused: an import with a plugin only adds a model, it never changes one.
    fn model_name(env: &Env, req: &PluginImport<'_>) -> Result<String, String> {
        let stem = req.path.file_stem().and_then(|s| s.to_str()).unwrap_or("model");
        let name = req.name.unwrap_or(stem).trim().to_string();
        if name.is_empty() {
            return Err("the model name is empty".into());
        }
        if model::find_by_name(&env.world, &name).is_some() {
            return Err(format!("the document has an entity named '{name}' already; give the model another name"));
        }
        Ok(name)
    }

    fn level(level: LogLevel) -> &'static str {
        match level {
            LogLevel::Debug => "debug",
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
        }
    }
}
