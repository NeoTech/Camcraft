//! WebAssembly plugins in the app: the user plugins folder, the install of a package folder, the
//! approval grants, the listing and the removal, and the import of a model through an approved importer
//! plugin into the document, as one undo step of the existing `ImportModel` command.
//! The CLI (`cli_plugin`) and the MCP tools (`mcp::plugin_tools`) call these functions; each answer is
//! JSON. Plugin code runs only in the desktop app: in the browser build each call refuses by name.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md); the folder rule is the one of
//! the user machines folder (`machine::store`, #287); the platforms' published per-user data locations.

mod import;
mod manage;

use std::ffi::OsString;
use std::path::PathBuf;

pub(crate) use import::{PluginImport, import_with_plugin};
pub use manage::{approve, check, install, list, remove};

/// The override: an absolute folder of installed plugins.
pub const ENV_VAR: &str = "CAMCRAFT_PLUGINS";

/// The refusal of each plugin call in the browser build, which has no WebAssembly compiler for plugins.
pub const DESKTOP_ONLY: &str = "plugins run in the desktop app only";

/// The user plugins folder from an environment lookup, for the named platform (`std::env::consts::OS`):
/// `CAMCRAFT_PLUGINS`, else `<platform data folder>/camcraft/plugins`, the same order as the user
/// machines folder. Pure, so the order is testable without the process environment. `None`: no home.
#[must_use]
pub fn user_dir_for(os: &str, get: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let abs = |k: &str| get(k).map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(dir) = abs(ENV_VAR) {
        return Some(dir);
    }
    let data = match os {
        "windows" => abs("APPDATA"),
        "macos" => abs("HOME").map(|h| h.join("Library").join("Application Support")),
        _ => abs("XDG_DATA_HOME").or_else(|| abs("HOME").map(|h| h.join(".local").join("share"))),
    }?;
    Some(data.join("camcraft").join("plugins"))
}

/// The user plugins folder for this process.
#[must_use]
pub fn user_dir() -> Option<PathBuf> {
    user_dir_for(std::env::consts::OS, |k| std::env::var_os(k))
}

/// The user plugins folder, or the refusal that says how to set one.
pub(crate) fn user_dir_or_refuse() -> Result<PathBuf, String> {
    user_dir().ok_or_else(|| format!("no user plugins folder (set {ENV_VAR} or a home folder)"))
}

/// Refuses each plugin call in the browser build.
#[cfg(target_arch = "wasm32")]
pub(crate) fn desktop_only() -> Result<(), String> {
    Err(DESKTOP_ONLY.to_string())
}

/// Plugin calls run in the desktop app.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn desktop_only() -> Result<(), String> {
    Ok(())
}

/// The text of a plugin refusal, for the CLI and MCP answers.
pub(crate) fn refusal(error: camcraft_plugin::PluginError) -> String {
    error.to_string()
}
