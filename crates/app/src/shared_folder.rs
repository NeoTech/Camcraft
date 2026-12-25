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

/// Why a save under the name of a conflict copy is refused; the stores put
/// the name before it. The lists hide such a file, so the save would seem
/// to do nothing.
pub const CONFLICT_NAME_REFUSAL: &str = "has the name of a conflict copy of a sync service \
(\"conflicted copy\" or \".sync-conflict-\"): the list does not show such a file - choose a different name";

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
thread_local! {
    /// The test seam of [`fail_next_entry`].
    static FAIL_NEXT_ENTRY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Make the next entry that [`list_files`] reads on this thread an error,
/// as when the drive goes away in the middle of the list.
#[cfg(test)]
fn fail_next_entry() {
    FAIL_NEXT_ENTRY.with(|f| f.set(true));
}

/// The files of `dir` with the extension `ext`, by name, without the
/// conflict copies. A folder that is not there holds no file. An error of
/// the folder or of one entry is the error of the list: an entry has no
/// name to show. A file that cannot be looked at (a link that goes in a
/// circle, a drive that went away) stays in the list with its error, so
/// the caller can name it; a file that went away since its entry was read
/// is only left out. A list that is short without a word reads as "the
/// other files are gone", and the one-time star of the machines is
/// recorded for it.
pub(crate) fn list_files(dir: &Path, ext: &str) -> std::io::Result<Vec<(PathBuf, Option<std::io::Error>)>> {
    use std::io::ErrorKind::NotFound;
    let entries = match std::fs::read_dir(dir) {
        Err(e) if e.kind() == NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut out = Vec::new();
    for entry in entries {
        #[cfg(test)]
        {
            if FAIL_NEXT_ENTRY.with(std::cell::Cell::take) {
                return Err(std::io::Error::other("the drive went away during the list"));
            }
        }
        let p = entry?.path();
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)) || is_conflict_copy(&p) {
            continue;
        }
        match std::fs::metadata(&p) {
            Ok(m) if m.is_file() => out.push((p, None)),
            Err(e) if e.kind() != NotFound => out.push((p, Some(e))),
            _ => {}
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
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

    /// A name that the lists hide is refused at the save, with the reason.
    #[test]
    fn a_save_under_the_name_of_a_conflict_copy_is_refused_with_the_reason() {
        let dir = std::env::temp_dir();
        for name in ["mill (conflicted copy 2026-12-25)", "mill.sync-conflict-20261225-101500-ABCDEFG.mch"] {
            let why = crate::machine::store::file_in(&dir, name).expect_err("refused").to_string();
            assert!(why.contains(name) && why.contains("the list does not show such a file"), "{why}");
            let why = crate::post_store::file_in(&dir, name).expect_err("refused");
            assert!(why.contains(name) && why.contains("the list does not show such a file"), "{why}");
        }
        assert_eq!(crate::machine::store::file_in(&dir, "conflict mill"), Ok(dir.join("conflict mill.mch")));
        assert_eq!(crate::post_store::file_in(&dir, "copy of fanuc"), Ok(dir.join("copy of fanuc.cps")));
    }

    /// Only a machines folder that is not there is an empty list. A folder
    /// that is there and cannot be read is a row, and gives no star.
    #[test]
    fn a_machines_folder_that_cannot_be_read_is_a_row_and_one_that_is_not_there_is_empty() {
        use crate::machine::library::{scan_dir, star_seed_ids};
        let dir = tempfile::tempdir().expect("temp dir");
        let absent = scan_dir(&dir.path().join("machines"));
        assert!(absent.is_empty(), "not there yet: the first save makes it");
        assert_eq!(star_seed_ids(&absent), Some(Vec::new()), "nothing to wait for");
        // A file in the place of the folder: the read fails, and not with "not found".
        let file = dir.path().join("in-the-way");
        std::fs::write(&file, "").expect("a file");
        let rows = scan_dir(&file);
        assert_eq!(rows.len(), 1, "one row for the folder");
        let why = rows[0].refusals.first().expect("the row says why").to_string();
        assert!(why.contains("cannot be read") && why.contains("in-the-way"), "{why}");
        assert_eq!(star_seed_ids(&rows), None, "the files were not seen: no star is given or recorded");
    }

    /// A list that breaks at one entry is not a short list: the machines
    /// get the row of the folder and no star, and the posts get the error.
    #[test]
    fn a_list_that_breaks_at_one_entry_is_an_error_and_not_a_short_list() {
        use crate::machine::library::{scan_dir, star_seed_ids};
        let dir = tempfile::tempdir().expect("temp dir");
        for name in ["a.mch", "b.mch", "a.cps", "b.cps"] {
            std::fs::write(dir.path().join(name), "{}").expect("a file");
        }
        assert_eq!(scan_dir(dir.path()).len(), 2, "both machines without the error");
        assert_eq!(crate::post_store::user_files(dir.path()).map(|f| f.len()), Ok(2), "both posts without the error");
        super::fail_next_entry();
        let rows = scan_dir(dir.path());
        assert_eq!(rows.len(), 1, "one row for the folder, not a short list");
        let why = rows[0].refusals.first().expect("the row says why").to_string();
        assert!(why.contains("cannot be read") && why.contains("went away"), "{why}");
        assert_eq!(star_seed_ids(&rows), None, "no star is given or recorded for a list that broke");
        super::fail_next_entry();
        let why = crate::post_store::user_files(dir.path()).expect_err("the list broke");
        assert!(why.contains("user posts folder") && why.contains("went away"), "{why}");
        // A file that is gone since its entry was read (a link to nothing) is only left out.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.path().join("gone"), dir.path().join("c.cps")).expect("a link");
            assert_eq!(crate::post_store::user_files(dir.path()).map(|f| f.len()), Ok(2));
        }
    }

    /// One file that cannot be looked at (a link to itself) does not hide
    /// the other machines: it is a row that names the file, and no star is
    /// recorded. The posts name the file in their error.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_looked_at_is_named_and_does_not_hide_the_others() {
        use crate::machine::library::{scan_dir, star_seed_ids};
        let dir = tempfile::tempdir().expect("temp dir");
        for name in ["a.mch", "b.mch", "a.cps"] {
            std::fs::write(dir.path().join(name), "{}").expect("a file");
        }
        std::os::unix::fs::symlink(dir.path().join("c.mch"), dir.path().join("c.mch")).expect("a link to itself");
        let rows = scan_dir(dir.path());
        assert_eq!(rows.len(), 3, "the two machines and one row for the link");
        assert!(rows[0].refusals.iter().chain(&rows[1].refusals).all(|r| !r.to_string().contains("c.mch")), "the others are read as before");
        let why = rows[2].refusals.first().expect("the row says why").to_string();
        assert!(why.contains("c.mch") && why.contains("cannot be read"), "{why}");
        assert_eq!(star_seed_ids(&rows), None, "a file was not seen: no star is given or recorded");
        assert_eq!(crate::post_store::user_files(dir.path()).map(|f| f.len()), Ok(1), "the posts have no such file");
        std::os::unix::fs::symlink(dir.path().join("d.cps"), dir.path().join("d.cps")).expect("a link to itself");
        let why = crate::post_store::user_files(dir.path()).expect_err("a post file was not seen");
        assert!(why.contains("d.cps") && why.contains("user posts folder"), "{why}");
    }

    /// The same for a folder without the right to read it. Unix only: the
    /// test takes the right away with the mode bits. It says so and checks
    /// nothing when the folder can still be read (a run as root).
    #[cfg(unix)]
    #[test]
    fn a_machines_folder_without_the_read_right_is_a_row() {
        use crate::machine::library::{scan_dir, star_seed_ids};
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("temp dir");
        let machines = dir.path().join("machines");
        std::fs::create_dir(&machines).expect("the folder");
        std::fs::write(machines.join("a.mch"), "{}").expect("a machine file");
        std::fs::set_permissions(&machines, std::fs::Permissions::from_mode(0o000)).expect("no rights");
        let readable = std::fs::read_dir(&machines).is_ok();
        let rows = scan_dir(&machines);
        std::fs::set_permissions(&machines, std::fs::Permissions::from_mode(0o700)).expect("rights back");
        if readable {
            eprintln!("skipped: this user reads a folder of mode 000 (root)");
            return;
        }
        assert_eq!(rows.len(), 1, "one row for the folder, not an empty list");
        let why = rows[0].refusals.first().expect("the row says why").to_string();
        assert!(why.contains("cannot be read") && why.contains("machines"), "{why}");
        assert_eq!(star_seed_ids(&rows), None);
    }
}
