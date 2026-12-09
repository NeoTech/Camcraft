//! Project save text and atomic file replacement.
//!
//! Provenance: our own `.camproj` JSON and standard same-folder atomic
//! replace semantics.

use super::*;

/// The project file's text, exactly what [`save`] writes (#1431): the
/// browser build hands it to a download instead of a path.
pub fn save_text(world: &World) -> Result<String, ProjectError> {
    let file = super::wire::collect(world);
    for dto in &file.entities {
        super::validate::validate_kind(dto, dto.kind.unwrap_or(EntityKind::Model))?;
    }
    super::model_group_dto::validate_members(&file.entities)?;
    super::shared_geometry_dto::validate_all(&file.entities)?; // #5985
    serde_json::to_string_pretty(&file).map_err(|error| {
        tracing::warn!("project not saved: {error}");
        corrupt(error.to_string())
    })
}

/// Write the project to `path` through a temp file in the same folder and
/// a rename, so a save that fails keeps the old file whole and no other
/// program reads half a project. A missing folder and a project file that
/// this process cannot write are refused, as the plain write that this
/// replaces refused them.
pub fn save(world: &World, path: &Path) -> Result<(), ProjectError> {
    let text = save_text(world)?;
    if let Err(error) = write_project(path, &text) {
        tracing::warn!(file = %crate::logging::file_name(path), "project not saved: {error}");
        return Err(error.into());
    }
    tracing::info!(file = %crate::logging::file_name(path), bytes = text.len(), "project saved");
    Ok(())
}

/// Save the project to `path` as a NEW file: a file at `path` is never
/// replaced, also one that another process creates while this one runs.
/// The text is written to a temp file in the same folder and published
/// under `path` only if that name is still free at the moment of
/// publication; otherwise the save is refused with `AlreadyExists` and
/// the file there keeps its bytes. A missing folder is refused, as for
/// [`save`].
pub fn save_new(world: &World, path: &Path) -> Result<(), ProjectError> {
    save_new_after(world, path, || {})
}

/// [`save_new`], with `staged` run after the text is made and the folder
/// checked, just before publication (a test creates the file there).
fn save_new_after(world: &World, path: &Path, staged: impl FnOnce()) -> Result<(), ProjectError> {
    let text = save_text(world)?;
    folder_exists(path)?;
    staged();
    if let Err(error) = crate::machine::store::write_atomic_new(path, &text) {
        tracing::warn!(file = %crate::logging::file_name(path), "project not saved: {error}");
        return Err(error.into());
    }
    tracing::info!(file = %crate::logging::file_name(path), bytes = text.len(), "new project saved");
    Ok(())
}

/// The folder of `path` exists: the shared writer would create it, and a
/// project save does not.
fn folder_exists(path: &Path) -> std::io::Result<()> {
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    if folder.is_dir() {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("folder {} does not exist", folder.display()),
        ))
    }
}

/// The checks and the atomic write of [`save`]. The shared writer creates
/// a missing folder and, on Linux and macOS, its rename replaces any file
/// that the folder allows, a read-only one included: a project save does
/// neither, so both are checked first.
fn write_project(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    folder_exists(path)?;
    if std::fs::metadata(path).is_ok_and(|metadata| metadata.permissions().readonly()) {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!("{} is read-only", path.display()),
        ));
    }
    // The mode alone does not say that this process may write the file.
    // On Unix a file that another user owns can have mode 0644 and still
    // refuse a write with EACCES; `rename(2)` would replace it, because
    // the rename needs write permission on the folder only. Open the file
    // for writing, as the plain write that this save replaces did, with
    // no truncate and no create. A path that does not exist is made by
    // the temp file and the rename.
    let unwritable = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .is_err_and(|error| error.kind() != ErrorKind::NotFound);
    if unwritable {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!("{} is read-only", path.display()),
        ));
    }
    crate::machine::store::write_atomic(path, text).map_err(|error| match error {
        crate::machine::store::SaveError::Io(why) => Error::other(why),
        other => Error::other(other.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #4831 review: a file that another process creates after the caller
    /// checked the name, and before publication, is never replaced.
    #[test]
    fn a_new_save_refuses_a_file_created_just_before_publication() {
        let dir = tempfile::tempdir().expect("test folder");
        let path = dir.path().join("new.camproj");
        assert!(!path.exists(), "the name is free when the caller checks it");
        let world = crate::world::new_world();
        let theirs = "the other process's project";
        let got = save_new_after(&world, &path, || std::fs::write(&path, theirs).expect("the other process saves"));
        let kept = std::fs::read_to_string(&path).expect("the file is there");
        match got {
            Err(ProjectError::Io(e)) => assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists, "{e}"),
            other => panic!("the save must be refused as AlreadyExists, got {other:?}"),
        }
        assert_eq!(kept, theirs, "the other process's file keeps its bytes");
    }

    /// The same save into a free name writes the project.
    #[test]
    fn a_new_save_writes_a_free_name() {
        let dir = tempfile::tempdir().expect("test folder");
        let path = dir.path().join("new.camproj");
        let world = crate::world::new_world();
        save_new(&world, &path).expect("a free name is saved");
        let text = std::fs::read_to_string(&path).expect("saved");
        assert_eq!(text, save_text(&world).expect("text"));
    }
}
