//! #8278: one writer for the user library files (fixtures, cut recipes,
//! tool components), so that two programs that edit one file keep both
//! entries. An edit of a library is "read the file, change one entry,
//! write the whole file". [`update`] notes what the file holds before the
//! read and looks again just before it puts the new file in place: when
//! the file changed in between (another PC saved), nothing is written
//! from the old content - the edit runs again on the new content.
//!
//! The new file is staged in a temp file beside the target and renamed
//! over it, so a reader never sees half a file. The temp name carries the
//! process, a counter of this process and the clock, so two PCs with one
//! process number do not share it. A library in a shared folder that is
//! gone is refused by name before anything is made
//! (`shared_folder::check_available`).
//!
//! Limit, stated: the look and the rename are two steps with no lock, so
//! a save by another PC between the two is still lost. The window is two
//! file-system calls, not the whole read-change-write as before.
//!
//! Provenance: our own design from issue #8278 (decision
//! `docs/decisions/8278-shared-library-folder.md`): the optimistic
//! "compare, then swap, else read again" loop of the textbooks, over the
//! write-temp-then-rename pattern of the `std::fs::rename` docs.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// How often one edit is applied again before it is refused by name.
pub const TRIES: usize = 5;

/// What a library file holds at one moment: `None` = no file; else its
/// length and its first bytes (all of them for a library under the read
/// limit).
type Stamp = Option<(u64, Vec<u8>)>;

fn stamp(path: &Path) -> std::io::Result<Stamp> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let len = file.metadata()?.len();
    let mut head = Vec::new();
    file.take(crate::data_dir::MAX_LIBRARY_BYTES).read_to_end(&mut head)?;
    Ok(Some((len, head)))
}

thread_local! {
    /// The test seam of [`before_next_swap`].
    static BEFORE_SWAP: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

/// Run `f` one time in the next [`update`] of this thread, after its edit
/// is staged and before it looks at the file again. A test plays the
/// second writer there; the program never calls this.
#[doc(hidden)]
pub fn before_next_swap(f: impl FnOnce() + 'static) {
    BEFORE_SWAP.with(|slot| *slot.borrow_mut() = Some(Box::new(f)));
}

/// The temp file of one write: hidden, beside `path`, never shared.
fn temp_path(path: &Path) -> Option<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    Some(dir.join(format!(".{name}.{}.{n}.{clock:x}.tmp", std::process::id())))
}

/// Write `text` to a new temp file beside `path`. The library's folder is
/// made when it is missing; a shared folder that is gone is refused first.
fn stage(path: &Path, text: &str) -> Result<PathBuf, String> {
    crate::shared_folder::check_available(path)?;
    let io = |e: std::io::Error| format!("{}: {e}", path.display());
    let dir = path.parent().ok_or_else(|| format!("{} has no folder", path.display()))?;
    let tmp = temp_path(path).ok_or_else(|| format!("{} names no file", path.display()))?;
    std::fs::create_dir_all(dir).map_err(io)?;
    let wrote = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()
    })();
    if let Err(e) = wrote {
        let _ = std::fs::remove_file(&tmp);
        return Err(io(e));
    }
    Ok(tmp)
}

fn swap(tmp: &Path, path: &Path) -> Result<(), String> {
    std::fs::rename(tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(tmp);
        format!("{}: {e}", path.display())
    })
}

/// Write `text` as the whole file `path`, atomically, whatever the file
/// holds now (a first save, a copy to a new place).
pub fn replace(path: &Path, text: &str) -> Result<(), String> {
    let tmp = stage(path, text)?;
    swap(&tmp, path)
}

/// Change the library file `path`. `edit` reads the file and gives the
/// new text of the whole file, or `None` when there is nothing to write;
/// its refusal is returned as it is. When the file changed between the
/// read and the write, `edit` runs again on the new content, at most
/// [`TRIES`] times. A disk refusal, in words, goes through `disk`.
pub fn update<E>(
    path: &Path,
    disk: impl Fn(String) -> E,
    mut edit: impl FnMut() -> Result<Option<String>, E>,
) -> Result<(), E> {
    for _ in 0..TRIES {
        crate::shared_folder::check_available(path).map_err(&disk)?;
        let before = stamp(path).map_err(|e| disk(format!("{}: {e}", path.display())))?;
        let Some(text) = edit()? else { return Ok(()) };
        let tmp = stage(path, &text).map_err(&disk)?;
        if let Some(second_writer) = BEFORE_SWAP.with(|slot| slot.borrow_mut().take()) {
            second_writer();
        }
        match stamp(path) {
            Ok(now) if now == before => return swap(&tmp, path).map_err(&disk),
            Ok(_) => {
                let _ = std::fs::remove_file(&tmp);
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(disk(format!("{}: {e}", path.display())));
            }
        }
    }
    Err(disk(format!(
        "{}: another program changed the library {TRIES} times during this save - nothing was written, save again",
        path.display()
    )))
}

#[cfg(test)]
mod tests {
    use super::{replace, update, TRIES};

    fn lines(path: &std::path::Path) -> Vec<String> {
        std::fs::read_to_string(path).map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default()
    }

    /// One writer of a library of lines: read, add `line`, write.
    fn add(path: &std::path::Path, line: &str, mut after_read: impl FnMut()) -> Result<(), String> {
        update(path, |e| e, || {
            let mut all = lines(path);
            after_read();
            all.push(line.to_owned());
            Ok(Some(all.join("\n")))
        })
    }

    #[test]
    fn a_file_that_changed_after_the_read_gets_the_edit_again() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("lib").join("lines.txt");
        replace(&path, "start").expect("the start state");
        let mut other = Some(());
        add(&path, "first", || {
            if other.take().is_some() {
                add(&path, "second", || ()).expect("the other writer");
            }
        })
        .expect("the first writer");
        assert_eq!(lines(&path), ["start", "second", "first"], "both entries are kept");
        let left: Vec<_> = std::fs::read_dir(dir.path().join("lib")).expect("folder").flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "no temp file is left: {left:?}");
    }

    #[test]
    fn a_file_that_never_stands_still_is_refused_by_name_and_keeps_the_other_writes() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("lines.txt");
        let mut n = 0;
        let why = add(&path, "mine", || {
            n += 1;
            replace(&path, &format!("other {n}")).expect("the other writer");
        })
        .expect_err("the file changed each time");
        assert!(why.contains("another program changed the library") && why.contains("lines.txt"), "{why}");
        assert_eq!(n, TRIES);
        assert_eq!(lines(&path), [format!("other {TRIES}")], "nothing of this writer is there");
    }

    #[test]
    fn an_edit_with_nothing_to_write_makes_no_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("sub").join("lines.txt");
        assert_eq!(update(&path, |e: String| e, || Ok(None)), Ok(()));
        assert!(!dir.path().join("sub").exists(), "not even the folder is made");
    }
}
