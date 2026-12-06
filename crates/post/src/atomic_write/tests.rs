//! Unit tests of the atomic writer (#5891).

use super::*;
use std::io::Write;

fn failing(file: &mut fs::File) -> io::Result<()> {
    file.write_all(b"PARTIAL")?;
    Err(io::Error::other("disk full (forced)"))
}

fn leftovers(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn writes_a_new_file_and_replaces_an_old_one() {
    let dir = tempfile::tempdir().expect("dir");
    let p = dir.path().join("prog.nc");
    write_atomic(&p, b"ONE\n").expect("create");
    write_atomic(&p, b"TWO\n").expect("replace");
    assert_eq!(fs::read_to_string(&p).expect("read"), "TWO\n");
    assert_eq!(leftovers(dir.path()), vec!["prog.nc"]);
}

#[test]
fn a_failure_mid_write_keeps_the_old_file_and_leaves_no_temp() {
    let dir = tempfile::tempdir().expect("dir");
    let p = dir.path().join("prog.nc");
    fs::write(&p, "OLD PROGRAM\n").expect("old");
    let err = write_atomic_with(&p, failing).expect_err("must fail");
    assert!(err.contains("disk full") && err.contains("prog.nc"), "{err}");
    assert_eq!(fs::read_to_string(&p).expect("read"), "OLD PROGRAM\n");
    assert_eq!(leftovers(dir.path()), vec!["prog.nc"]);
}

#[test]
fn a_failure_without_an_old_file_creates_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let p = dir.path().join("prog.nc");
    assert!(write_atomic_with(&p, failing).is_err());
    assert!(leftovers(dir.path()).is_empty());
}

#[test]
fn a_read_only_destination_is_refused_by_name_and_kept() {
    let dir = tempfile::tempdir().expect("dir");
    let p = dir.path().join("locked.nc");
    fs::write(&p, "LOCKED\n").expect("old");
    let mut perms = fs::metadata(&p).expect("meta").permissions();
    perms.set_readonly(true);
    fs::set_permissions(&p, perms).expect("ro");
    let err = write_atomic(&p, b"NEW\n").expect_err("refused");
    assert!(err.contains("locked.nc") && err.contains("read-only"), "{err}");
    assert_eq!(fs::read_to_string(&p).expect("read"), "LOCKED\n");
    assert_eq!(leftovers(dir.path()), vec!["locked.nc"]);
    let mut perms = fs::metadata(&p).expect("meta").permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    fs::set_permissions(&p, perms).expect("rw");
}

#[test]
fn a_directory_destination_is_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let err = write_atomic(dir.path(), b"X").expect_err("refused");
    assert!(err.contains("is a directory"), "{err}");
}

#[cfg(unix)]
#[test]
fn a_symlink_keeps_its_link_and_its_target_gets_the_new_program() {
    let dir = tempfile::tempdir().expect("dir");
    let target = dir.path().join("share.nc");
    let link = dir.path().join("prog.nc");
    fs::write(&target, "OLD\n").expect("old");
    std::os::unix::fs::symlink(&target, &link).expect("link");
    write_atomic(&link, b"NEW\n").expect("write");
    assert!(fs::symlink_metadata(&link).expect("meta").file_type().is_symlink());
    assert_eq!(fs::read_to_string(&target).expect("read"), "NEW\n");
}

#[cfg(unix)]
#[test]
fn a_dangling_symlink_is_refused_by_name() {
    let dir = tempfile::tempdir().expect("dir");
    let link = dir.path().join("prog.nc");
    std::os::unix::fs::symlink(dir.path().join("gone.nc"), &link).expect("link");
    let err = write_atomic(&link, b"NEW\n").expect_err("refused");
    assert!(err.contains("prog.nc") && err.contains("symlink"), "{err}");
    assert!(!dir.path().join("gone.nc").exists());
}

#[cfg(unix)]
#[test]
fn the_file_mode_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("dir");
    let p = dir.path().join("prog.nc");
    fs::write(&p, "OLD\n").expect("old");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o640)).expect("mode");
    write_atomic(&p, b"NEW\n").expect("write");
    let mode = fs::metadata(&p).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode, 0o640);
}
