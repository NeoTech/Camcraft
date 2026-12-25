//! Where the user's machine files live and how one is written (issue
//! #383): the user machines folder, resolved per the #287 decision, and
//! the validated, atomic save.
//!
//! Provenance: our own resolver, specced from the decision recorded on
//! #287 (`CAMCRAFT_MACHINES`, else `<platform data dir>/camcraft/machines`)
//! and the platforms' published per-user data locations (Windows
//! `%APPDATA%`, macOS `~/Library/Application Support`, the XDG Base
//! Directory spec's `$XDG_DATA_HOME` / `~/.local/share`); the atomic save
//! is the write-temp-then-rename pattern from the `std::fs::rename` docs.
//!
//! A save is all or nothing: the text is validated first and a refused
//! file is never written; a good one goes to a temp file beside the
//! target and is renamed over it, so a crash mid-write leaves the old
//! file whole, never half a machine.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use super::validate::{validate_text, Refusal};

/// The override: an absolute folder of user `.mch` files.
pub const ENV_VAR: &str = "CAMCRAFT_MACHINES";

/// The user machines folder from an environment lookup, for the named
/// platform (`std::env::consts::OS`). Pure, so the order is testable
/// without touching the process environment. `None` = no home to put
/// one in (the pane then lists the shipped library only, and Save As
/// says why it cannot save).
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
    Some(data.join("camcraft").join("machines"))
}

/// The user machines folder for this process: `CAMCRAFT_MACHINES`, else
/// `machines` in the shared library folder (#8278), else the default.
#[must_use]
pub fn user_dir() -> Option<PathBuf> {
    crate::shared_folder::resolve(ENV_VAR, "machines", || user_dir_for(std::env::consts::OS, |k| std::env::var_os(k)))
}

/// Why a save did not happen. Nothing was written in every case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// The validator refused the file; each refusal by name.
    Refused(Vec<Refusal>),
    /// A shipped machine, or one never saved: it needs Save As.
    NeedsSaveAs,
    /// Save As would replace this file; ask before replacing.
    Exists(PathBuf),
    /// No user machines folder could be resolved.
    NoFolder,
    /// The file name is not a plain name.
    BadName(String),
    /// The disk refused (the OS error, in words).
    Io(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Refused(r) => {
                write!(f, "not saved - {} refusal{}", r.len(), if r.len() == 1 { "" } else { "s" })
            }
            SaveError::NeedsSaveAs => write!(f, "a shipped or new machine is saved with Save As"),
            SaveError::Exists(p) => write!(f, "{} already exists", p.display()),
            SaveError::NoFolder => {
                write!(f, "no user machines folder (set {ENV_VAR} or a home folder)")
            }
            SaveError::BadName(why) => write!(f, "file name {why}"),
            SaveError::Io(e) => write!(f, "not saved - {e}"),
        }
    }
}

/// A Save As name made into a `.mch` file name in `dir`: refused when
/// empty or when it names a folder (`/`, `\`, `..`), so a save can only
/// ever land in the user machines folder.
pub fn file_in(dir: &Path, name: &str) -> Result<PathBuf, SaveError> {
    let n = name.trim();
    if n.is_empty() {
        return Err(SaveError::BadName("is empty".to_owned()));
    }
    if n.contains(['/', '\\', ':']) || n.starts_with('.') {
        return Err(SaveError::BadName(format!("'{n}' must be a plain name, not a path")));
    }
    let file = if n.to_ascii_lowercase().ends_with(".mch") { n.to_owned() } else { format!("{n}.mch") };
    // #8278: the machine list does not show a file with such a name.
    if crate::shared_folder::is_conflict_copy(Path::new(&file)) {
        return Err(SaveError::BadName(format!("'{n}' {}", crate::shared_folder::CONFLICT_NAME_REFUSAL)));
    }
    Ok(dir.join(file))
}

/// The temp file that [`write_atomic`] writes before its rename: a hidden
/// file beside `path`, named for the target, this process and the calling
/// thread. Two saves at the same moment run on two threads (an autosave
/// and a save by the user), so they never share a temp file; the saves of
/// one thread run one after another, so its name can repeat. `None` when
/// `path` names no file. A machine file and a post file do not use this
/// name (#8278, `write_library_file`): two PCs can have the same process
/// and thread number.
#[must_use]
pub fn temp_path_for(path: &Path) -> Option<PathBuf> {
    let dir = path.parent()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    Some(dir.join(format!(".{name}.{}.{}.tmp", std::process::id(), thread_number())))
}

/// A number for the calling thread, taken from one counter the first time
/// the thread asks and kept for the thread's life: different threads of
/// this process never get the same number.
fn thread_number() -> usize {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    thread_local! {
        static NUMBER: usize = NEXT.fetch_add(1, Ordering::Relaxed);
    }
    NUMBER.with(|n| *n)
}

/// Write `text` to `path` atomically: a temp file in the same folder,
/// flushed, then renamed over the target. The folder is created when
/// missing. On any failure the temp file is removed and the target is
/// as it was. Machine files, preferences, recent files, view settings
/// and project files all save through here.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), SaveError> {
    publish_atomic(path, text, Staged::ThisPc, |tmp, path| std::fs::rename(tmp, path))
        .map_err(|e| SaveError::Io(e.to_string()))
}

/// [`write_atomic`] for a file of a user library (a machine, a post): the
/// folder can be one that two PCs write (#8278), so the temp file has a
/// name of its own (`library_write::temp_path`) and must be a new file.
pub(crate) fn write_library_file(path: &Path, text: &str) -> Result<(), SaveError> {
    publish_atomic(path, text, Staged::SharedFolder, |tmp, path| std::fs::rename(tmp, path))
        .map_err(|e| SaveError::Io(e.to_string()))
}

/// Publish a complete file of a user library only if its name is still
/// available. Linking the staged file checks for an existing name at the
/// point of publication.
///
/// #8278: not each file system can make a hard link (FAT, exFAT, some
/// network mounts and drives of sync services). When the link fails for a
/// reason that is not "the name is taken", [`claim_then_rename`] publishes
/// the file: it still never replaces a file that was there, and no part
/// of the text is under the final name at any time.
pub(crate) fn write_atomic_new(path: &Path, text: &str) -> std::io::Result<()> {
    publish_atomic(path, text, Staged::SharedFolder, |tmp, path| match link_new(tmp, path) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => claim_then_rename(tmp, path),
        done => done,
    })
}

/// What a test runs between the claim of a name and the rename.
type AfterClaim = Box<dyn FnOnce(&Path, &Path)>;

thread_local! {
    /// The test seam of [`fail_next_link`].
    static FAIL_NEXT_LINK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The test seam of [`after_next_claim`].
    static AFTER_CLAIM: std::cell::RefCell<Option<AfterClaim>> = const { std::cell::RefCell::new(None) };
}

/// Make the next hard link of this thread fail as it does on a file system
/// without hard links. A test plays such a drive; the program never calls this.
#[doc(hidden)]
pub fn fail_next_link() {
    FAIL_NEXT_LINK.with(|f| f.set(true));
}

/// Run `hook(staged file, final name)` once on this thread, after the next
/// claim of a name without a hard link and before its rename. A test plays
/// a reader, a drive that goes away or the other PC there; the program
/// never calls this.
#[doc(hidden)]
pub fn after_next_claim(hook: impl FnOnce(&Path, &Path) + 'static) {
    AFTER_CLAIM.with(|h| *h.borrow_mut() = Some(Box::new(hook)));
}

fn link_new(tmp: &Path, path: &Path) -> std::io::Result<()> {
    if FAIL_NEXT_LINK.with(std::cell::Cell::take) {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "this file system makes no hard links"));
    }
    std::fs::hard_link(tmp, path)
}

/// Publish the staged file `tmp` as the new file `path` without a hard
/// link. An empty new file claims the name (`create_new`: a name that is
/// taken is refused with `AlreadyExists` and that file is not touched).
/// Then the staged file, which is whole and synced, is renamed over the
/// claim. So a reader sees no file, an empty file or the whole file, and
/// never a part of it: a part of a post script can load and post without
/// its end.
///
/// When the rename fails, the claim is removed only while it is still
/// empty: a file with content there is the save of another writer. If the
/// empty file cannot be removed (the drive went away), the error says that
/// it can be there. Each error after the claim has a kind and a text of
/// its own, never `AlreadyExists`.
fn claim_then_rename(tmp: &Path, path: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    drop(std::fs::OpenOptions::new().write(true).create_new(true).open(path)?);
    if let Some(hook) = AFTER_CLAIM.with(|h| h.borrow_mut().take()) {
        hook(tmp, path);
    }
    let Err(e) = std::fs::rename(tmp, path) else { return Ok(()) };
    let left = match std::fs::metadata(path) {
        Ok(m) if m.len() == 0 => std::fs::remove_file(path).is_err(),
        Ok(_) => false,
        Err(gone) => gone.kind() != ErrorKind::NotFound,
    };
    // The kind is not the one of the rename: `AlreadyExists` after the
    // claim is not "the name is taken", which the caller answers with a
    // hint to overwrite.
    let hint = if left { " - an empty file of this name can be left there: remove it" } else { "" };
    Err(Error::other(format!("the name was free, but the new file could not be put in its place ({e}){hint}")))
}

/// How the temp file of one save is named and made.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Staged {
    /// The name of [`temp_path_for`]; a temp file that a crash left behind
    /// is written over by the next save.
    ThisPc,
    /// A name that no other writer has, and a file that must be new.
    SharedFolder,
}

fn publish_atomic(
    path: &Path,
    text: &str,
    staged: Staged,
    publish: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind, Write};

    let dir = path.parent().ok_or_else(|| Error::new(ErrorKind::InvalidInput, format!("{} has no folder", path.display())))?;
    let named = if staged == Staged::SharedFolder { crate::library_write::temp_path(path) } else { temp_path_for(path) };
    let tmp = named.ok_or_else(|| Error::new(ErrorKind::InvalidInput, format!("{} names no file", path.display())))?;
    // #8278: a shared library folder that is gone is named, never made.
    crate::shared_folder::check_available(path).map_err(|why| Error::new(ErrorKind::NotFound, why))?;
    std::fs::create_dir_all(dir)?;
    // A temp file that this save did not make is not removed below.
    let mut f = match staged {
        Staged::SharedFolder => crate::library_write::create_staged(&tmp)?,
        Staged::ThisPc => std::fs::File::create(&tmp)?,
    };
    let wrote = (|| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        publish(&tmp, path)
    })();
    let _ = std::fs::remove_file(&tmp);
    wrote
}

/// Validate, then write atomically. A refused file is not written, and a
/// text over the read limit of a machine file is refused (#8341).
pub fn save_text(path: &Path, text: &str) -> Result<(), SaveError> {
    crate::data_dir::check_written_size(path, text.len(), crate::data_dir::MAX_BYTES)
        .map_err(|e| SaveError::Io(e.to_string()))?;
    let refusals = validate_text(text);
    if !refusals.is_empty() {
        return Err(SaveError::Refused(refusals));
    }
    write_library_file(path, text)
}
