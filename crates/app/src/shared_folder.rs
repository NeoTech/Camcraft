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
//! A sync service can leave a second copy of a file beside it when two
//! PCs saved it at one time. [`is_conflict_copy`] knows the two usual
//! names of such a copy; the folder scans of the machines and the posts
//! do not list it.
//!
//! Provenance: our own design from issue #8278 (decision
//! `docs/decisions/8278-shared-library-folder.md`); no vendor material.
//! The two names of a conflict copy are the ones that the sync services
//! state in their public user documentation.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// The folder in force; `None` = each library is in its default folder.
static SETTING: RwLock<Option<PathBuf>> = RwLock::new(None);

/// How often the folder in force changed in this process.
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// Put the shared library folder in force, or take it away (`None`). A
/// folder that is not absolute is not taken (it would resolve against
/// the working directory): the setting is then `None`.
pub fn set(dir: Option<PathBuf>) {
    let dir = dir.filter(|d| d.is_absolute());
    let mut slot = SETTING.write().unwrap_or_else(std::sync::PoisonError::into_inner);
    if *slot != dir {
        *slot = dir;
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

/// A number that is different after each change of the folder in force.
/// A window that lists a library keeps it, and knows from a different
/// number that its rows are of the folder before the change.
#[must_use]
pub fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

/// `true` when the file name of `path` is the name that a sync service
/// gives to its second copy of a file: `... (conflicted copy ...)` or
/// `....sync-conflict-...`, in each case of letters.
#[must_use]
pub fn is_conflict_copy(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    name.contains("conflicted copy") || name.contains(".sync-conflict-")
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
    use super::{check_available_in, is_conflict_copy, resolve_with};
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

    /// A conflict copy keeps the extension of its file, so only its name tells.
    #[test]
    fn a_conflict_copy_of_a_sync_service_is_known_by_its_name() {
        for name in ["mill (conflicted copy 2026-12-24).mch", "mill (PC-2's Conflicted Copy 2026-12-24).MCH", "fanuc.sync-conflict-20261224-101500-ABCDEFG.cps"] {
            assert!(is_conflict_copy(Path::new(name)), "{name}");
        }
        for name in ["mill.mch", "conflict mill.mch", "sync-conflict.cps", "copy of fanuc.cps"] {
            assert!(!is_conflict_copy(Path::new(name)), "{name}");
        }
    }

    /// The scans of the machines and the posts do not list a conflict copy.
    #[test]
    fn a_conflict_copy_is_not_listed_with_the_machines_or_the_posts() {
        let dir = tempfile::tempdir().expect("temp dir");
        for name in ["a.mch", "a (conflicted copy 2026-12-24).mch", "a.sync-conflict-20261224-101500-ABCDEFG.mch"] {
            std::fs::write(dir.path().join(name), "{}").expect("a machine file");
        }
        for name in ["p.cps", "p (conflicted copy 2026-12-24).cps", "p.sync-conflict-20261224-101500-ABCDEFG.cps"] {
            std::fs::write(dir.path().join(name), "").expect("a post file");
        }
        let machines: Vec<String> =
            crate::machine::library::scan_dir(dir.path()).iter().map(|e| e.source.label()).collect();
        assert_eq!(machines, [dir.path().join("a.mch").display().to_string()]);
        assert_eq!(crate::post_store::user_files(dir.path()), Ok(vec![dir.path().join("p.cps")]));
    }
}
