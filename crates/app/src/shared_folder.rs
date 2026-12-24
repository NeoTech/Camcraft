//! #8278: the shared library folder. One folder, set in the app and kept
//! in the preferences, that the user libraries without a folder setting
//! of their own follow: machines, posts, fixtures and cut recipes each
//! take a folder of their name in it. The order for each library is: its
//! own environment variable, then this folder, then the default folder of
//! the system. The folder is a setting of this process, as the
//! environment is: the UI sets it when it reads the preferences. A
//! headless run reads no preferences, so it follows the variables only.
//!
//! A shared folder can be gone (a network drive that is not connected).
//! Then a library in it is not read as empty and is not written: each
//! reader and writer asks [`check_available`] first and names the folder.
//!
//! Provenance: our own design from issue #8278 (decision
//! `docs/decisions/8278-shared-library-folder.md`); no vendor material.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// The folder in force; `None` = each library is in its default folder.
static SETTING: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Put the shared library folder in force, or take it away (`None`). A
/// folder that is not absolute is not taken (it would resolve against
/// the working directory): the setting is then `None`.
pub fn set(dir: Option<PathBuf>) {
    let dir = dir.filter(|d| d.is_absolute());
    match SETTING.write() {
        Ok(mut slot) => *slot = dir,
        Err(poisoned) => *poisoned.into_inner() = dir,
    }
}

/// The shared library folder in force.
#[must_use]
pub fn setting() -> Option<PathBuf> {
    match SETTING.read() {
        Ok(slot) => slot.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    }
}

/// The folder of one library, from an environment lookup: the library's
/// own variable `env_var` when it names an absolute folder, else the
/// folder `sub` in `shared`, else `fallback` (the default folder of the
/// system). Pure, so the order is testable without the process state.
#[must_use]
pub fn resolve_with(
    shared: Option<&Path>,
    env_var: &str,
    sub: &str,
    get: impl Fn(&str) -> Option<OsString>,
    fallback: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(dir) = get(env_var).map(PathBuf::from).filter(|p| p.is_absolute()) {
        return Some(dir);
    }
    match shared {
        Some(root) => Some(root.join(sub)),
        None => fallback(),
    }
}

/// [`resolve_with`] over the folder in force and the process environment.
#[must_use]
pub fn resolve(env_var: &str, sub: &str, fallback: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    resolve_with(setting().as_deref(), env_var, sub, |k| std::env::var_os(k), fallback)
}

/// Refuse `path` by name when it is in the shared library folder and that
/// folder is not there. A path outside the shared folder always passes.
pub fn check_available(path: &Path) -> Result<(), String> {
    check_available_in(setting().as_deref(), path)
}

/// [`check_available`] for the shared folder `shared`.
pub fn check_available_in(shared: Option<&Path>, path: &Path) -> Result<(), String> {
    match shared {
        Some(root) if path.starts_with(root) && !root.is_dir() => Err(format!(
            "the shared library folder {} is not available - {} is not read and nothing is written",
            root.display(),
            path.display()
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{check_available_in, resolve_with};
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    #[test]
    fn the_own_variable_then_the_shared_folder_then_the_default() {
        let root = std::env::temp_dir().join("camcraft-8278-order");
        let own = std::env::temp_dir().join("camcraft-8278-own");
        let default = || Some(PathBuf::from("default"));
        let none = |_: &str| None::<OsString>;
        let stated = |k: &str| (k == "CAMCRAFT_X").then(|| own.clone().into_os_string());
        assert_eq!(resolve_with(Some(&root), "CAMCRAFT_X", "x", stated, default), Some(own.clone()));
        assert_eq!(resolve_with(Some(&root), "CAMCRAFT_X", "x", none, default), Some(root.join("x")));
        assert_eq!(resolve_with(None, "CAMCRAFT_X", "x", none, default), Some(PathBuf::from("default")));
        let relative = |_: &str| Some(OsString::from("relative/folder"));
        assert_eq!(resolve_with(None, "CAMCRAFT_X", "x", relative, default), Some(PathBuf::from("default")));
    }

    /// The folder is kept in the preferences file, and only as an absolute path.
    #[test]
    fn the_preference_keeps_an_absolute_folder_and_refuses_a_relative_one() {
        use crate::prefs::ViewPrefs;
        let folder = std::env::temp_dir().join("camcraft-8278-pref").to_string_lossy().into_owned();
        assert!(!ViewPrefs::default().to_json().contains("sharedLibraryDir"), "not set is the absent key");
        let set = ViewPrefs { shared_library_dir: Some(folder), ..ViewPrefs::default() };
        let (back, notes) = ViewPrefs::from_json(&set.to_json()).expect("the file reads");
        assert_eq!((back.shared_library_dir, notes.len()), (set.shared_library_dir, 0));
        let relative = ViewPrefs { shared_library_dir: Some("parts/lib".into()), ..ViewPrefs::default() };
        let (back, notes) = ViewPrefs::from_json(&relative.to_json()).expect("the file reads");
        assert_eq!(back.shared_library_dir, None, "a relative folder is not used");
        assert!(notes.iter().any(|n| n.contains("sharedLibraryDir") && n.contains("parts/lib")), "{notes:?}");
    }

    #[test]
    fn only_a_path_in_a_missing_shared_folder_is_refused() {
        let there = tempfile::tempdir().expect("temp dir");
        let gone = there.path().join("gone");
        let inside = gone.join("fixtures").join("fixtures.camfixtures");
        let why = check_available_in(Some(&gone), &inside).expect_err("the folder is gone");
        assert!(why.contains("shared library folder") && why.contains("gone"), "{why}");
        assert_eq!(check_available_in(Some(&gone), Path::new("/elsewhere/file")), Ok(()));
        assert_eq!(check_available_in(Some(there.path()), &there.path().join("machines").join("a.mch")), Ok(()));
        assert_eq!(check_available_in(None, &inside), Ok(()));
    }
}
