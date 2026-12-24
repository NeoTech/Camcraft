//! #3645: where the user's component library lives and how it is
//! edited: one `components.camcomponents` in the user components folder,
//! resolved as the user fixtures folder is (`fixture_library::store`):
//! `CAMCRAFT_COMPONENTS`, else `<platform data dir>/camcraft/components`.
//! A save and a delete are file edits, not document commands: nothing
//! here touches a world or the undo history, and each write is all or
//! nothing.
//!
//! Provenance: the platforms' published per-user data locations (Windows
//! `%APPDATA%`, macOS `~/Library/Application Support`, the XDG Base
//! Directory spec); the atomic save is the write-temp-then-rename
//! pattern from the `std::fs::rename` docs.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{is_builtin_id, parse, to_text, LibraryComponent};

/// The override: an absolute folder that holds the library file.
pub const ENV_VAR: &str = "CAMCRAFT_COMPONENTS";
/// The library's file name in the folder.
pub const LIBRARY_FILE: &str = "components.camcomponents";

/// The user components folder from an environment lookup, for the named
/// platform (`std::env::consts::OS`). Pure, so the order is testable
/// without the process environment. `None`: no home to put one in.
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
    Some(data.join("camcraft").join("components"))
}

/// The user components folder for this process. The shared library
/// folder (#8278) does not move it: My library has its own setting (#5396).
#[must_use]
pub fn user_dir() -> Option<PathBuf> {
    user_dir_for(std::env::consts::OS, |k| std::env::var_os(k))
}

/// The library file in `dir`.
#[must_use]
pub fn library_path(dir: &Path) -> PathBuf {
    dir.join(LIBRARY_FILE)
}

/// The library at `path`. A missing file is the empty library (nothing
/// saved yet); an unreadable or refused file is an error, never "empty".
pub fn load(path: &Path) -> Result<Vec<LibraryComponent>, String> {
    crate::shared_folder::check_available(path)?;
    match crate::data_dir::read_bounded_text(path, crate::data_dir::MAX_LIBRARY_BYTES) {
        Ok(text) => parse(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Write `entries` to `path` atomically: a temp file in the same folder,
/// flushed, then renamed over the target. The folder is made when it is
/// missing. On a failure the temp file is removed and the target stays
/// as it was. A built-in id, or an id twice, is refused before a write.
pub fn save(path: &Path, entries: &[LibraryComponent]) -> Result<(), String> {
    crate::library_write::replace(path, &checked_text(path, entries)?)
}

/// The library of the text that `library_write::update` read (`None` =
/// no file yet): an edit works on the content that is compared (#8278).
fn read(path: &Path, held: Option<&str>) -> Result<Vec<LibraryComponent>, String> {
    held.map_or_else(|| Ok(Vec::new()), |text| parse(text).map_err(|e| format!("{}: {e}", path.display())))
}

/// The file text of `entries`, or why they are not saved to `path`.
fn checked_text(path: &Path, entries: &[LibraryComponent]) -> Result<String, String> {
    for (i, e) in entries.iter().enumerate() {
        let id = e.component.id();
        if is_builtin_id(id) {
            return Err(format!("tool component '{id}' is built in - it is not saved to the user library"));
        }
        if entries[..i].iter().any(|o| o.component.id() == id) {
            return Err(format!("tool component '{id}' is saved twice"));
        }
    }
    let text = to_text(entries)?;
    crate::data_dir::check_written_size(path, text.len(), crate::data_dir::MAX_LIBRARY_BYTES).map_err(|e| e.to_string())?;
    Ok(text)
}

/// Add `entry` to the library at `path`, or replace the entry of its id.
/// #8278: an entry that another program saved meanwhile is kept.
pub fn put(path: &Path, entry: LibraryComponent) -> Result<(), String> {
    crate::library_write::update(path, |e| e, |held| {
        let mut lib = read(path, held)?;
        match lib.iter_mut().find(|e| e.component.id() == entry.component.id()) {
            Some(slot) => *slot = entry.clone(),
            None => lib.push(entry.clone()),
        }
        checked_text(path, &lib).map(Some)
    })
}

/// Remove the entry `id` from the library at `path`. There is no undo,
/// as for a deleted machine file.
pub fn delete(path: &Path, id: &str) -> Result<(), String> {
    let id = id.trim();
    if is_builtin_id(id) {
        return Err(format!("tool component '{id}' is built in - it can not be deleted"));
    }
    crate::library_write::update(path, |e| e, |held| {
        let mut lib = read(path, held)?;
        let before = lib.len();
        lib.retain(|e| e.component.id() != id);
        if lib.len() == before {
            return Err(format!("no tool component '{id}' in the library"));
        }
        checked_text(path, &lib).map(Some)
    })
}
