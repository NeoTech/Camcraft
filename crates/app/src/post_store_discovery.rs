//! #9624: shared post discovery for the Library and picker.
//! Provenance: our own file identities and the post store's bounded reader.

use std::path::{Path, PathBuf};

use camcraft_post::data_scan::FolderScan;

use super::user_files;

/// The shared desktop discovery input: shipped scan, user-folder files, and
/// explicit selected paths that are present outside those folders. An absent
/// selected path is left to the caller's missing row; a present but unreadable
/// path must still enter the list so its diagnostic is not lost. Paths, not
/// basenames, identify files.
#[must_use]
pub fn discover(scan: &FolderScan, user_dir: Option<&Path>, selected: &[String]) -> FolderScan {
    let files = user_dir
        .and_then(|dir| user_files(dir).ok())
        .unwrap_or_default();
    discover_files(scan, &files, selected)
}

/// The discovery input when the caller already read the user folder. The
/// shipped scan and the explicit file paths are still merged by identity.
#[must_use]
pub fn discover_files(scan: &FolderScan, files: &[PathBuf], selected: &[String]) -> FolderScan {
    let mut out = scan.clone();
    for path in files {
        add_file(&mut out, path);
    }
    for id in selected {
        let path = Path::new(id);
        if !matches!(std::fs::symlink_metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        {
            add_file(&mut out, path);
        }
    }
    out
}

fn add_file(scan: &mut FolderScan, path: &Path) {
    if scan.extra.iter().any(|(_, p)| p == path) {
        return;
    }
    let label = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    scan.extra.push((label, path.to_path_buf()));
}
