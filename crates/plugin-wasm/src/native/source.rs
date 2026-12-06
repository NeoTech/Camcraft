//! The files that an importer reads through the `source` interface: the imported file, and with the
//! `input_folder` permission the files next to it. `MemorySource` keeps them in memory; `FileSource` reads
//! them from disk and refuses a symbolic link. The host checks each path before a source sees it.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md); std::fs and std::io.
//! Written fresh.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The input of a run. `path` is "" for the imported file, or a checked plain relative path (`parts/a.stl`)
/// in the folder of that file.
pub trait Source: Send {
    /// The name of the imported file, without folders.
    fn name(&self) -> String;
    /// The size of the file at `path`, or `None` when there is no such file.
    fn size(&mut self, path: &str) -> std::io::Result<Option<u64>>;
    /// Fills `buf` from `offset` of the file at `path`. Returns the number of bytes read; 0 at the end.
    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> std::io::Result<usize>;
    /// `path` when it exists; else the one file whose path is the same when case is ignored; else `None`.
    fn resolve(&mut self, path: &str) -> std::io::Result<Option<String>>;
}

/// Files in memory: the imported file and, for tests and for callers that have them, its neighbours.
#[derive(Debug, Clone, Default)]
pub struct MemorySource {
    name: String,
    files: BTreeMap<String, Vec<u8>>,
}

impl MemorySource {
    /// The imported file `name` with these bytes.
    pub fn new(name: &str, bytes: Vec<u8>) -> MemorySource {
        let mut files = BTreeMap::new();
        files.insert(String::new(), bytes);
        MemorySource { name: name.to_string(), files }
    }

    /// Adds a file next to the imported file, at a relative path such as `parts/a.stl`.
    pub fn with_file(mut self, path: &str, bytes: Vec<u8>) -> MemorySource {
        self.files.insert(path.to_string(), bytes);
        self
    }
}

impl Source for MemorySource {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn size(&mut self, path: &str) -> std::io::Result<Option<u64>> {
        Ok(self.files.get(path).map(|b| b.len() as u64))
    }

    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let bytes = self.files.get(path).ok_or_else(|| Error::from(ErrorKind::NotFound))?;
        let start = usize::try_from(offset).unwrap_or(usize::MAX).min(bytes.len());
        let part = bytes.get(start..).unwrap_or(&[]);
        let n = part.len().min(buf.len());
        if let (Some(to), Some(from)) = (buf.get_mut(..n), part.get(..n)) {
            to.copy_from_slice(from);
        }
        Ok(n)
    }

    fn resolve(&mut self, path: &str) -> std::io::Result<Option<String>> {
        if self.files.contains_key(path) {
            return Ok(Some(path.to_string()));
        }
        let mut matches = self.files.keys().filter(|k| !k.is_empty() && k.to_lowercase() == path.to_lowercase());
        Ok(match (matches.next(), matches.next()) {
            (Some(one), None) => Some(one.clone()),
            _ => None,
        })
    }
}

/// The imported file on disk, and the files of its folder. A symbolic link is refused, also as a folder
/// part of a path.
#[derive(Debug, Clone)]
pub struct FileSource {
    file: PathBuf,
    folder: PathBuf,
    name: String,
}

impl FileSource {
    /// The source of the file at `path`. Refuses a path that is not a regular file or that is a link.
    pub fn new(path: &Path) -> std::io::Result<FileSource> {
        regular_file(path)?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // A file named without a folder is in the current one ("" is no folder to list).
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf();
        Ok(FileSource { file: path.to_path_buf(), folder, name })
    }

    /// The disk path of `path`, with each part checked: no link, and a regular file at the end.
    fn locate(&self, path: &str) -> std::io::Result<Option<PathBuf>> {
        if path.is_empty() {
            return Ok(Some(self.file.clone()));
        }
        let mut at = self.folder.clone();
        for part in path.split('/') {
            at.push(part);
            match std::fs::symlink_metadata(&at) {
                Ok(meta) if meta.file_type().is_symlink() => return Err(Error::other("a symbolic link is not read")),
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e),
            }
        }
        regular_file(&at).map(|()| Some(at))
    }
}

/// Refuses a path that is a link or not a regular file.
fn regular_file(path: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(Error::other("a symbolic link is not read"));
    }
    if !meta.is_file() {
        return Err(Error::other("it is not a regular file"));
    }
    Ok(())
}

impl Source for FileSource {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn size(&mut self, path: &str) -> std::io::Result<Option<u64>> {
        match self.locate(path)? {
            Some(at) => Ok(Some(std::fs::metadata(at)?.len())),
            None => Ok(None),
        }
    }

    fn read_at(&mut self, path: &str, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let at = self.locate(path)?.ok_or_else(|| Error::from(ErrorKind::NotFound))?;
        let mut file = File::open(at)?;
        file.seek(SeekFrom::Start(offset))?;
        let mut filled = 0;
        while let Some(rest) = buf.get_mut(filled..).filter(|r| !r.is_empty()) {
            match file.read(rest) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(filled)
    }

    fn resolve(&mut self, path: &str) -> std::io::Result<Option<String>> {
        if self.locate(path)?.is_some() {
            return Ok(Some(path.to_string()));
        }
        // Each part, ignoring case: one match in its folder, not hidden.
        let mut at = self.folder.clone();
        let mut spelled: Vec<String> = Vec::new();
        for (i, part) in path.split('/').enumerate() {
            // Each folder part is checked before it is listed: a link is never followed, so nothing
            // behind it can be learned, and a file used as a folder holds nothing.
            if i > 0 {
                let meta = std::fs::symlink_metadata(&at)?;
                if meta.file_type().is_symlink() {
                    return Err(Error::other("a symbolic link is not read"));
                }
                if !meta.is_dir() {
                    return Ok(None);
                }
            }
            let mut found = None;
            for entry in std::fs::read_dir(&at)? {
                let name = entry?.file_name().to_string_lossy().into_owned();
                if !name.starts_with('.') && name.to_lowercase() == part.to_lowercase() {
                    if found.is_some() {
                        return Ok(None);
                    }
                    found = Some(name);
                }
            }
            let Some(name) = found else { return Ok(None) };
            at.push(&name);
            spelled.push(name);
        }
        let spelled = spelled.join("/");
        Ok(self.locate(&spelled)?.map(|_| spelled))
    }
}
