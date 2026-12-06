//! Publication of posted NC files (#5852): one program, or a whole set
//! of programs, replaces the previous output only when every write
//! succeeds. A failure returns an error and leaves the previous files
//! byte for byte; a half-written program never stands at a destination.
//!
//! Provenance: our own design (issue #5852). The same-folder temp file
//! renamed over its target is the general atomic-replace technique of
//! POSIX `rename(2)` and Win32 `MoveFileEx`, as the project save uses.

use std::fs::Permissions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// A fresh number for temp names in this process.
fn next_number() -> usize {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The folder a file lives in (`.` for a bare file name).
fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// A hidden temp name beside `target`. It is short and does not carry
/// the target's name, so a long program name never makes it too long.
fn temp_beside(target: &Path, kind: &str) -> PathBuf {
    folder_of(target).join(format!(".camcraft-{}-{}.{kind}", std::process::id(), next_number()))
}

/// Write `text` to a new file at `path` and flush it to the disk.
fn write_synced(path: &Path, text: &str) -> io::Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()
}

/// The file a destination names: itself, or the file its symbolic link
/// points to (a link into a machine share keeps getting the program). A
/// link whose target cannot be resolved is refused by name.
fn resolve(path: &Path) -> Result<PathBuf, String> {
    path.file_name().ok_or_else(|| format!("{}: no file name", path.display()))?;
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => std::fs::canonicalize(path)
            .map_err(|e| format!("cannot write {}: the link's target cannot be resolved: {e}", path.display())),
        _ => Ok(path.to_path_buf()),
    }
}

/// The permissions of the previous file at `target`, `None` when there
/// is none (a folder there makes the final rename fail). A read-only
/// file is refused by name: posting never overrides that protection.
fn previous(path: &Path, target: &Path) -> Result<Option<Permissions>, String> {
    match std::fs::metadata(target) {
        Ok(meta) if meta.is_dir() => Ok(None),
        Ok(meta) if meta.permissions().readonly() => {
            Err(format!("cannot write {}: the file is read-only", path.display()))
        }
        Ok(meta) => Ok(Some(meta.permissions())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot write {}: {e}", path.display())),
    }
}

/// Stage `text` beside `target` with the previous file's permissions.
fn stage(target: &Path, text: &str, perms: Option<&Permissions>) -> (PathBuf, io::Result<()>) {
    let new = temp_beside(target, "new");
    let wrote = write_synced(&new, text);
    if let (Ok(()), Some(perms)) = (&wrote, perms) {
        // Best effort: a share that refuses a mode change still gets the program.
        let _ = std::fs::set_permissions(&new, perms.clone());
    }
    (new, wrote)
}

/// Write one program to `path` atomically: a temp file beside its
/// target, then renamed over it. On any failure the temp file is
/// removed and the previous file stays as it was.
pub(super) fn write_one(path: &Path, text: &str) -> Result<(), String> {
    write_one_with(path, text, |tmp, target| std::fs::rename(tmp, target))
}

/// [`write_one`] with the final step given, so a test can make it fail.
fn write_one_with(
    path: &Path,
    text: &str,
    publish: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    let target = resolve(path)?;
    let perms = previous(path, &target)?;
    let (tmp, wrote) = stage(&target, text, perms.as_ref());
    wrote.and_then(|()| publish(&tmp, &target)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("cannot write {}: {e}", path.display())
    })
}

/// One destination of a set while it is published.
struct Slot<'a> {
    path: &'a Path,
    /// The file written: `path`, or the target of its link.
    target: PathBuf,
    /// The staged new program beside `target`.
    new: PathBuf,
    /// The previous file is there (its permissions).
    perms: Option<Permissions>,
    /// A second name of the previous file, kept until the set is in place.
    backup: Option<PathBuf>,
    /// The new program stands at `target`.
    placed: bool,
}

/// A second name for the previous file beside `target`: a hard link,
/// or a copy where the file system has none. The destination itself
/// is never moved, so it holds a whole program at every moment.
fn keep_previous(target: &Path) -> io::Result<PathBuf> {
    let backup = temp_beside(target, "old");
    if std::fs::hard_link(target, &backup).is_ok() {
        return Ok(backup);
    }
    match std::fs::copy(target, &backup) {
        Ok(_) => Ok(backup),
        Err(e) => {
            let _ = std::fs::remove_file(&backup);
            Err(e)
        }
    }
}

/// Write every file or none: each new program staged beside its target,
/// then each previous file given a second name and the new one renamed
/// over the target. A failure puts every previous file back, removes
/// the new ones and returns the error, so the previous set stands.
pub(super) fn write_all(files: &[(&Path, &str)]) -> Result<(), String> {
    write_all_with(files, |new, target| std::fs::rename(new, target))
}

/// [`write_all`] with the placing rename given, so a test can make it fail.
fn write_all_with(
    files: &[(&Path, &str)],
    mut place: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    let mut slots: Vec<Slot> = Vec::with_capacity(files.len());
    for (path, text) in files {
        let staged = resolve(path).and_then(|target| {
            let perms = previous(path, &target)?;
            let (new, wrote) = stage(&target, text, perms.as_ref());
            slots.push(Slot { path, target, new, perms, backup: None, placed: false });
            wrote.map_err(|e| format!("cannot write {}: {e}", path.display()))
        });
        if let Err(err) = staged {
            return Err(roll_back(&slots, err));
        }
    }
    for i in 0..slots.len() {
        let slot = &mut slots[i];
        if slot.perms.is_some() {
            match keep_previous(&slot.target) {
                Ok(backup) => slot.backup = Some(backup),
                Err(e) => {
                    let err = format!("cannot keep the previous {}: {e}", slot.path.display());
                    return Err(roll_back(&slots, err));
                }
            }
        }
        if let Err(e) = place(&slot.new, &slot.target) {
            let err = format!("cannot write {}: {e}", slot.path.display());
            return Err(roll_back(&slots, err));
        }
        slot.placed = true;
    }
    // Every file is in place: a second name left behind is untidy, not
    // a wrong program - never a refusal after the write.
    for backup in slots.iter().filter_map(|s| s.backup.as_ref()) {
        let _ = std::fs::remove_file(backup);
    }
    Ok(())
}

/// Put the previous set back, last slot first, remove every staged
/// file, and return `err` - with every restore that failed named, and
/// its second name kept so that no previous file is lost.
fn roll_back(slots: &[Slot], err: String) -> String {
    let mut failed = Vec::new();
    for slot in slots.iter().rev() {
        let undone = match (&slot.backup, slot.placed) {
            (Some(backup), true) => std::fs::rename(backup, &slot.target).map_err(|e| {
                format!("{}: {e}; the previous file is kept at {}", slot.path.display(), backup.display())
            }),
            (Some(backup), false) => {
                let _ = std::fs::remove_file(backup); // the target was never replaced
                Ok(())
            }
            (None, true) => std::fs::remove_file(&slot.target).map_err(|e| format!("{}: {e}", slot.path.display())),
            (None, false) => Ok(()),
        };
        if let Err(why) = undone {
            failed.push(why);
        }
        if !slot.placed {
            let _ = std::fs::remove_file(&slot.new);
        }
    }
    if failed.is_empty() {
        return err;
    }
    format!("{err}; the previous files were not all restored: {}", failed.join("; "))
}

#[cfg(test)]
#[path = "posting_write_tests.rs"]
mod tests;
