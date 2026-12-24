//! #8278: one writer for the user library files (fixtures, cut recipes,
//! tool components), so that two programs that edit one file keep both
//! entries. An edit of a library is "read the file, change one entry,
//! write the whole file". [`update`] reads the file one time, gives that
//! content to the edit, and looks again just before it puts the new file
//! in place: when the file changed in between (another PC saved), nothing
//! is written from the old content - the edit runs again on the new
//! content. The edit never reads the file itself, so the content that it
//! changed is the content that was compared. The second look compares the
//! file piece by piece with the bytes that were read; it keeps no second
//! copy of a large library in memory.
//!
//! The new file is staged in a temp file beside the target and renamed
//! over it, so a reader never sees half a file. The temp name carries the
//! process, a counter of this process and the clock, so two PCs with one
//! process number do not share it, and the temp file must be a new file:
//! a name that is taken is refused, never written over. The saves of the
//! machine and post files stage their file the same way
//! (`machine::store`). A library in a shared folder that is gone is
//! refused by name before anything is made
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
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// How often one edit is applied again before it is refused by name.
pub const TRIES: usize = 5;

/// What the library file `path` holds now: `None` = no file. A file over
/// the read limit of a library, or a path that is no regular file, is
/// refused by name, as the stores' `load` refuses it.
fn held(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match crate::data_dir::read_bounded_bytes(path, crate::data_dir::MAX_LIBRARY_BYTES) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// `true` when the library file `path` holds exactly `before` now (`None`
/// = no file). The file is compared piece by piece as it is read, so the
/// check keeps no second copy of a large library in memory.
fn still_holds(path: &Path, before: Option<&[u8]>) -> Result<bool, String> {
    use std::io::Read;
    let io = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(before.is_none()),
        Err(e) => return Err(io(e)),
    };
    let Some(mut rest) = before else { return Ok(false) };
    let meta = file.metadata().map_err(io)?;
    if !meta.is_file() || meta.len() != rest.len() as u64 {
        return Ok(false);
    }
    let mut piece = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut piece).map_err(io)?;
        if n == 0 {
            return Ok(rest.is_empty());
        }
        if n > rest.len() || piece[..n] != rest[..n] {
            return Ok(false);
        }
        rest = &rest[n..];
    }
}

/// A test seam: one call that the next [`update`] of this thread makes.
type Seam = RefCell<Option<Box<dyn FnOnce()>>>;

thread_local! {
    /// The test seam of [`after_next_read`].
    static AFTER_READ: Seam = const { RefCell::new(None) };
    /// The test seam of [`before_next_swap`].
    static BEFORE_SWAP: Seam = const { RefCell::new(None) };
}

fn play(seam: &'static std::thread::LocalKey<Seam>) {
    if let Some(second_writer) = seam.with(|slot| slot.borrow_mut().take()) {
        second_writer();
    }
}

/// Run `f` one time in the next [`update`] of this thread, after it read
/// the file and before its edit runs. A test plays the second writer
/// there; the program never calls this.
#[doc(hidden)]
pub fn after_next_read(f: impl FnOnce() + 'static) {
    AFTER_READ.with(|slot| *slot.borrow_mut() = Some(Box::new(f)));
}

/// Run `f` one time in the next [`update`] of this thread, after its edit
/// is staged and before it looks at the file again. A test plays the
/// second writer there; the program never calls this.
#[doc(hidden)]
pub fn before_next_swap(f: impl FnOnce() + 'static) {
    BEFORE_SWAP.with(|slot| *slot.borrow_mut() = Some(Box::new(f)));
}

/// The temp file of one write: hidden, beside `path`, never shared. Each
/// call gives a new name.
pub(crate) fn temp_path(path: &Path) -> Option<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    Some(dir.join(format!(".{name}.{}.{n}.{clock:x}.tmp", std::process::id())))
}

/// Make the temp file `tmp` for writing. It must be a new file: when the
/// name is taken (another PC made the same name), the call is refused and
/// the file of the other writer is not touched.
pub(crate) fn create_staged(tmp: &Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(tmp)
}

/// Write `text` to a new temp file beside `path`. The library's folder is
/// made when it is missing; a shared folder that is gone is refused first.
fn stage(path: &Path, text: &str) -> Result<PathBuf, String> {
    crate::shared_folder::check_available(path)?;
    let io = |e: std::io::Error| format!("{}: {e}", path.display());
    let dir = path.parent().ok_or_else(|| format!("{} has no folder", path.display()))?;
    let tmp = temp_path(path).ok_or_else(|| format!("{} names no file", path.display()))?;
    std::fs::create_dir_all(dir).map_err(io)?;
    // A temp file that was not made here is not removed here.
    let mut f = create_staged(&tmp).map_err(io)?;
    if let Err(e) = f.write_all(text.as_bytes()).and_then(|()| f.sync_all()) {
        drop(f);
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

/// Change the library file `path`. `edit` gets the text of the file as
/// it was read here (`None` = no file yet) and gives the new text of the
/// whole file, or `None` when there is nothing to write; its refusal is
/// returned as it is. `edit` does not read the file itself: the text that
/// it gets is the content that is compared before the write. When the file
/// changed between the read and the write, `edit` runs again on the new
/// content, at most [`TRIES`] times. A disk refusal, in words, goes
/// through `disk`.
pub fn update<E>(
    path: &Path,
    disk: impl Fn(String) -> E,
    mut edit: impl FnMut(Option<&str>) -> Result<Option<String>, E>,
) -> Result<(), E> {
    for _ in 0..TRIES {
        crate::shared_folder::check_available(path).map_err(&disk)?;
        let before = held(path).map_err(&disk)?;
        play(&AFTER_READ);
        let read = match &before {
            Some(bytes) => Some(std::str::from_utf8(bytes).map_err(|e| disk(format!("{}: {e}", path.display())))?),
            None => None,
        };
        let Some(text) = edit(read)? else { return Ok(()) };
        let tmp = stage(path, &text).map_err(&disk)?;
        play(&BEFORE_SWAP);
        match still_holds(path, before.as_deref()) {
            Ok(true) => return swap(&tmp, path).map_err(&disk),
            Ok(false) => {
                let _ = std::fs::remove_file(&tmp);
            }
            Err(why) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(disk(why));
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
    use super::{after_next_read, before_next_swap, create_staged, replace, still_holds, temp_path, update};

    fn lines(path: &std::path::Path) -> Vec<String> {
        std::fs::read_to_string(path).map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default()
    }

    /// One writer of a library of lines: take the text, add `line`, write.
    fn add(path: &std::path::Path, line: &str, mut after_read: impl FnMut()) -> Result<(), String> {
        update(path, |e| e, |held| {
            let mut all: Vec<&str> = held.map(|t| t.lines().collect()).unwrap_or_default();
            after_read();
            all.push(line);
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

    /// The count is written out here, not read from `TRIES`: a change of
    /// the constant must change this test, the guide and the decision.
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
        assert!(why.contains("another program changed the library 5 times") && why.contains("lines.txt"), "{why}");
        assert_eq!(n, 5, "the edit is applied five times, then refused");
        assert_eq!(lines(&path), ["other 5"], "nothing of this writer is there");
    }

    #[test]
    fn an_edit_with_nothing_to_write_makes_no_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("sub").join("lines.txt");
        assert_eq!(update(&path, |e: String| e, |_| Ok(None)), Ok(()));
        assert!(!dir.path().join("sub").exists(), "not even the folder is made");
    }

    /// The other writer adds a line right after the read and takes it back
    /// before the compare. The file then holds what was read, so the write
    /// goes on - from the text that was read, without the line that is gone.
    #[test]
    fn the_edit_works_on_the_content_that_is_compared() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("lines.txt");
        replace(&path, "start").expect("the start state");
        let (there, back) = (path.clone(), path.clone());
        after_next_read(move || replace(&there, "start\nsecond").expect("the other writer adds a line"));
        before_next_swap(move || replace(&back, "start").expect("the other writer takes it back"));
        let mut got = Vec::new();
        update(&path, |e: String| e, |held| {
            got.push(held.map(str::to_owned));
            Ok(Some(format!("{}\nmine", held.unwrap_or_default())))
        })
        .expect("the file is as it was read");
        assert_eq!(got, [Some("start".to_owned())], "the edit got the text that was read, one time");
        assert_eq!(lines(&path), ["start", "mine"], "the line that was taken back does not come back");
    }

    #[test]
    fn a_temp_name_is_new_each_time_and_a_taken_name_is_refused() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("mill.mch");
        let (one, two) = (temp_path(&path).expect("a name"), temp_path(&path).expect("a name"));
        assert_ne!(one, two, "two writes of one thread do not share a temp file");
        assert_eq!(one.parent(), path.parent(), "the temp file is beside the target");
        std::fs::write(&one, "the other writer").expect("the name is taken");
        let why = create_staged(&one).expect_err("a taken name is not written over");
        assert_eq!(why.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&one).expect("still there"), "the other writer");
    }

    /// The check before the write compares the file with the bytes that
    /// were read, piece by piece: a library of more than one piece too.
    #[test]
    fn the_check_before_the_write_sees_each_change_of_the_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("big.txt");
        assert_eq!(still_holds(&path, None), Ok(true), "no file then, no file now");
        assert_eq!(still_holds(&path, Some(b"x")), Ok(false), "the file went away");
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &big).expect("a library of several pieces");
        assert_eq!(still_holds(&path, Some(&big)), Ok(true));
        assert_eq!(still_holds(&path, None), Ok(false), "a file came");
        let mut other = big.clone();
        *other.last_mut().expect("bytes") ^= 1;
        assert_eq!(still_holds(&path, Some(&other)), Ok(false), "one byte in the last piece, the same length");
        assert_eq!(still_holds(&path, Some(&big[..big.len() - 1])), Ok(false), "a different length");
    }
}
