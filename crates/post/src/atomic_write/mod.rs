//! Crash-safe file writer for post.exe's program, log and trace files (#5891).
//! Provenance: the general write-temp, sync, rename-over pattern (POSIX
//! `rename(2)` atomicity; Windows `MoveFileExW` replace); this Rust is ours.
//!
//! A write goes to a sibling temp file, is flushed and synced, and only
//! then renamed over the destination. A failure at any step deletes the
//! temp file and leaves the old destination byte for byte. A read-only
//! destination is refused by name; a symlink's target is replaced (the link
//! stays); a dangling link is refused; the file mode is kept on unix.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write `bytes` to `dest` atomically. The error text names the path.
pub fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    write_atomic_with(dest, |file| file.write_all(bytes))
}

/// As [`write_atomic`], with the fill step as a seam: a test makes it fail
/// part-way and checks that the destination is untouched.
pub fn write_atomic_with(
    dest: &Path,
    fill: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> Result<(), String> {
    let name = dest.display();
    let target = resolve_target(dest)?;
    let kept = match fs::metadata(&target) {
        Ok(meta) if meta.is_dir() => return Err(format!("{name} is a directory")),
        Ok(meta) if meta.permissions().readonly() => {
            return Err(format!("{name} is read-only; refusing to replace it"));
        }
        Ok(meta) => Some(meta.permissions()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("cannot inspect {name}: {e}")),
    };
    let dir = match target.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!(".post-write-{}-{n}.tmp", std::process::id()));
    let result = stage(&temp, kept, fill).and_then(|()| fs::rename(&temp, &target));
    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&temp);
            Err(format!("{e} (temp file beside {name}; the old file is kept)"))
        }
    }
}

fn stage(
    temp: &Path,
    kept: Option<fs::Permissions>,
    fill: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(temp)?;
    fill(&mut file)?;
    file.flush()?;
    file.sync_all()?;
    #[cfg(unix)]
    if let Some(perms) = kept {
        file.set_permissions(perms)?;
    }
    #[cfg(not(unix))]
    let _ = kept;
    Ok(())
}

/// A symlink is followed to its target, so the link survives; a link that
/// points nowhere is refused by name.
fn resolve_target(dest: &Path) -> Result<PathBuf, String> {
    let name = dest.display();
    match fs::symlink_metadata(dest) {
        Ok(meta) if meta.file_type().is_symlink() => fs::canonicalize(dest)
            .map_err(|e| format!("{name} is a symlink with no usable target: {e}")),
        Ok(_) => Ok(dest.to_path_buf()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(dest.to_path_buf()),
        Err(e) => Err(format!("cannot inspect {name}: {e}")),
    }
}

#[cfg(test)]
mod tests;
