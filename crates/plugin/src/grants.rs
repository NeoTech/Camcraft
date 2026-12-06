//! The stored approvals: one grant file for each approved plugin, `<plugins>/.grants/<id>.json`. A grant
//! approves one exact package hash; a missing grant means that the plugin is off.
//! The save itself is the caller's atomic write (the app passes `machine::store::write_atomic`), so this
//! crate keeps no second copy of it.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md).

use std::path::{Path, PathBuf};

use crate::Grant;
use crate::folder::installed_dir;

/// The folder of the grant files, hidden in the plugins folder, so that a listing never reads it as a
/// plugin.
const GRANTS: &str = ".grants";

/// The grant file of the plugin `id`.
pub fn grant_path(root: &Path, id: &str) -> Result<PathBuf, String> {
    installed_dir(root, id)?;
    Ok(root.join(GRANTS).join(format!("{id}.json")))
}

/// The stored grant of the plugin `id`; `None` when it has none. A grant file that does not read, or
/// that is for another plugin, is refused by name: it never counts as an approval.
pub fn read_grant(root: &Path, id: &str) -> Result<Option<Grant>, String> {
    let path = grant_path(root, id)?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read the approval {}: {e}", path.display())),
    };
    let grant: Grant = serde_json::from_str(&text)
        .map_err(|e| format!("the approval {} is not valid ({e}); approve the plugin again", path.display()))?;
    if grant.plugin_id != id {
        return Err(format!("the approval {} is for the plugin `{}`; approve `{id}` again", path.display(), grant.plugin_id));
    }
    Ok(Some(grant))
}

/// Saves `grant` with `write_atomic`, which must replace the file whole or leave it as it was.
pub fn write_grant<E: std::fmt::Display>(
    root: &Path,
    grant: &Grant,
    write_atomic: impl FnOnce(&Path, &str) -> Result<(), E>,
) -> Result<PathBuf, String> {
    let path = grant_path(root, &grant.plugin_id)?;
    let text = serde_json::to_string_pretty(grant).map_err(|e| format!("the approval cannot be written: {e}"))?;
    write_atomic(&path, &format!("{text}\n")).map_err(|e| format!("the approval {} was not saved: {e}", path.display()))?;
    Ok(path)
}

/// Removes the grant of the plugin `id`. True when there was one.
pub fn remove_grant(root: &Path, id: &str) -> Result<bool, String> {
    let path = grant_path(root, id)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("cannot remove the approval {}: {e}", path.display())),
    }
}
