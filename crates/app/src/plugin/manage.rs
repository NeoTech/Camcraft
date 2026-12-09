//! The plugin commands that change no document: check a package folder, install it (or review it with a
//! dry run), approve its exact hash, list the installed plugins and remove one. The CLI and the MCP tools
//! call these; each answer is JSON, and each refusal is a plain-English text.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md), with the shape of SolidCraft's
//! published plugin install and approval flow (docs/plugins.md; MIT OR Apache-2.0). Written fresh.

use std::path::Path;

use camcraft_plugin::{Grant, LimitGrant, Package, PluginError, Version};
use serde_json::{Value, json};

use camcraft_plugin::{install_copy, installed_dir, left_out, read_grant, read_package, remove_grant, review, review_limits, write_grant};
use super::{desktop_only, refusal};

/// The checks of a package before it is installed: the manifest, the CamCraft version that it needs and
/// the component's imports and exports. The component is compiled; none of its code runs.
fn checked(dir: &Path) -> Result<Package, String> {
    desktop_only()?;
    let package = read_package(dir)?;
    let host = Version::parse(env!("CARGO_PKG_VERSION"))
        .ok_or_else(|| format!("this CamCraft version ({}) cannot be read", env!("CARGO_PKG_VERSION")))?;
    package.manifest.check_host(host).map_err(refusal)?;
    #[cfg(not(target_arch = "wasm32"))]
    camcraft_plugin_wasm::check_component(&package).map_err(refusal)?;
    Ok(package)
}

/// `plugin check <dir>`: the review of the package in `dir`. Installs nothing and runs no plugin code.
pub fn check(dir: &Path) -> Result<Value, String> {
    let package = checked(dir)?;
    let mut out = review(&package, &left_out(dir, &package.manifest.runtime.module));
    out["ok"] = json!(true);
    Ok(out)
}

/// `plugin install <dir> [--dry-run]`: copies `plugin.json` and the component into `<root>/<id>/`, all or
/// nothing. A dry run gives the same review and the approval hash, and writes nothing. A new plugin is
/// off: it runs only after `approve` with its exact hash.
pub fn install(root: &Path, dir: &Path, dry_run: bool) -> Result<Value, String> {
    let package = checked(dir)?;
    let mut out = review(&package, &left_out(dir, &package.manifest.runtime.module));
    out["dry_run"] = json!(dry_run);
    if dry_run {
        out["installed"] = json!(false);
        return Ok(out);
    }
    let folder = install_copy(root, &package)?;
    // An approval left from an earlier install of the same id never approves this package by accident:
    // it holds the hash of the earlier bytes. It is removed, so that the listing says "not approved".
    remove_grant(root, &package.manifest.id)?;
    out["installed"] = json!(true);
    out["folder"] = json!(folder.display().to_string());
    out["approved"] = json!(false);
    Ok(out)
}

/// `plugin approve <id> --hash <hex>`: stores the approval of the installed package with exactly this
/// hash. `limits` and `input_folder` can only narrow what the manifest asks for. Refuses another hash
/// (the package changed, or the review was of other bytes), a limit over the manifest's value and an
/// input folder that the manifest does not ask for.
pub fn approve(root: &Path, id: &str, hash: &str, limits_grant: LimitGrant, input_folder: bool) -> Result<Value, String> {
    desktop_only()?;
    let package = installed(root, id)?;
    if hash != package.hash() {
        return Err(refusal(PluginError::PermissionDenied(format!(
            "the hash {hash} is not the hash of the installed plugin `{id}` ({}); review it again with install --dry-run",
            package.hash()
        ))));
    }
    let grant = Grant { plugin_id: id.to_string(), approved_hash: hash.to_string(), limits: limits_grant, input_folder };
    let effective = grant.effective(&package).map_err(refusal)?;
    let path = write_grant(root, &grant, crate::machine::store::write_atomic)?;
    Ok(json!({
        "plugin": id,
        "approved_hash": hash,
        "limits": review_limits(&effective.limits),
        "input_folder": effective.input_folder,
        "approval_file": path.display().to_string(),
    }))
}

/// `plugin list`: each installed plugin with its version, whether it is approved, and whether the
/// approval is for the bytes on disk (`hash`: `ok`, `stale` or `not approved`). A folder that does not
/// read is listed with its problem.
pub fn list(root: &Path) -> Result<Value, String> {
    desktop_only()?;
    let mut rows = Vec::new();
    let mut names: Vec<String> = match std::fs::read_dir(root) {
        Ok(entries) => entries.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("cannot read the plugins folder {}: {e}", root.display())),
    };
    names.sort();
    for name in names.into_iter().filter(|n| !n.starts_with('.')) {
        rows.push(row(root, &name));
    }
    Ok(json!({ "folder": root.display().to_string(), "plugins": rows }))
}

fn row(root: &Path, name: &str) -> Value {
    let package = match installed(root, name) {
        Ok(p) => p,
        Err(problem) => return json!({ "id": name, "approved": false, "problem": problem }),
    };
    let m = &package.manifest;
    let (approved, hash) = match read_grant(root, name) {
        Ok(Some(g)) if g.allows(package.hash()) => (true, "ok".to_string()),
        Ok(Some(_)) => (false, "stale".to_string()),
        Ok(None) => (false, "not approved".to_string()),
        Err(problem) => (false, problem),
    };
    let entries: Vec<Value> = m
        .runtime
        .entries
        .iter()
        .map(|e| json!({ "name": e.name, "label": m.label_of(e), "extensions": e.extensions }))
        .collect();
    json!({
        "id": m.id, "name": m.name, "version": m.version.to_string(),
        "approved": approved, "hash": hash, "entries": entries,
    })
}

/// `plugin remove <id>`: deletes the installed package and its approval.
pub fn remove(root: &Path, id: &str) -> Result<Value, String> {
    desktop_only()?;
    let dir = installed_dir(root, id)?;
    let package = match std::fs::symlink_metadata(&dir) {
        Ok(meta) if meta.file_type().is_symlink() => std::fs::remove_file(&dir).map(|()| true),
        Ok(_) => std::fs::remove_dir_all(&dir).map(|()| true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
    .map_err(|e| format!("the plugin `{id}` was not removed: {e}"))?;
    let grant = remove_grant(root, id)?;
    if !package && !grant {
        return Err(format!("no plugin `{id}` is installed"));
    }
    Ok(json!({ "removed": id, "package_removed": package, "approval_removed": grant }))
}

/// The installed package of `id`. Its manifest id must be its folder name.
pub(crate) fn installed(root: &Path, id: &str) -> Result<Package, String> {
    let dir = installed_dir(root, id)?;
    if std::fs::symlink_metadata(&dir).is_err() {
        return Err(format!("no plugin `{id}` is installed in {}", root.display()));
    }
    let package = read_package(&dir)?;
    if package.manifest.id != id {
        return Err(format!("the folder `{id}` holds the plugin `{}`; remove it and install it again", package.manifest.id));
    }
    Ok(package)
}
