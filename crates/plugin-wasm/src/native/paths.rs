//! The check of a path that a plugin gives to `source`: "" is the imported file; any other path is a plain
//! relative path in the folder of that file, with no `..`, no hidden name, no absolute or drive part.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md), which follows the
//! `source` rules of SolidCraft's published plugin documentation (docs/plugins.md, "Importers"; MIT OR
//! Apache-2.0). Written fresh.

/// The longest path that a plugin can give.
const MAX_PATH_BYTES: usize = 1_024;

/// Refuses a path that is not a plain relative path under the folder of the imported file. The text says
/// why, in the user's words. "" is not checked here: it is the imported file.
pub(crate) fn check_relative(path: &str) -> Result<(), String> {
    let shown: String = path.chars().take(64).collect();
    if path.len() > MAX_PATH_BYTES {
        return Err(format!("the path `{shown}...` is longer than {MAX_PATH_BYTES} bytes"));
    }
    if path.chars().any(|c| c.is_control() || c == '\\' || c == ':') {
        return Err(format!("the path `{shown}` has a character that a plain relative path does not have"));
    }
    if path.starts_with('/') {
        return Err(format!("the path `{shown}` is not relative"));
    }
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(format!("the path `{shown}` has an empty, `.` or `..` part"));
        }
        if part.starts_with('.') {
            return Err(format!("the path `{shown}` names a hidden file or folder"));
        }
    }
    Ok(())
}
