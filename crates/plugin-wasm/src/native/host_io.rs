//! The host side of the `source` interface (the plugin reads its input) and of the `model` interface (the
//! plugin writes its result). Each call counts against the host-call limit. A path other than "" needs the
//! `input_folder` grant and a plain relative path. A read chunk is at most 1 MiB; a model chunk is at most
//! 1 MiB and the model at most 256 MiB, and a model over a limit fails the run.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md), with the `source` rules of
//! SolidCraft's published plugin documentation (docs/plugins.md; MIT OR Apache-2.0). Written fresh.

use camcraft_plugin::{Limit, MAX_CHUNK_BYTES, MAX_MODEL_BYTES};

use super::bindings::camcraft::plugin::{model, source, types};
use super::host::{State, short};
use super::paths::check_relative;

type Reply<T> = wasmtime::Result<Result<T, types::PluginError>>;

impl State {
    /// Refuses a path that the plugin may not read. "" is always the imported file.
    fn may_read(&self, path: &str) -> Result<(), types::PluginError> {
        if path.is_empty() {
            return Ok(());
        }
        if !self.input_folder {
            return Err(types::PluginError::PermissionDenied(format!(
                "reading `{}` needs the input_folder permission; the plugin may read only the file that is imported",
                short(path)
            )));
        }
        check_relative(path).map_err(types::PluginError::PermissionDenied)
    }
}

/// The plugin's error for a file that cannot be read.
fn io_error(path: &str, error: &std::io::Error) -> types::PluginError {
    types::PluginError::InvalidInput(types::FieldFailure {
        field: "path".into(),
        reason: format!("`{}` cannot be read: {error}", short(path)),
    })
}

impl source::Host for State {
    fn read(&mut self, path: String, offset: u64, len: u32) -> Reply<Vec<u8>> {
        self.count()?;
        if u64::from(len) > MAX_CHUNK_BYTES {
            let text = format!("{} {MAX_CHUNK_BYTES}", Limit::ChunkSize);
            return Ok(Err(types::PluginError::LimitExceeded(format!("limit exceeded: {text}"))));
        }
        if let Err(refusal) = self.may_read(&path) {
            return Ok(Err(refusal));
        }
        let size = match self.source.size(&path) {
            Ok(Some(size)) => size,
            Ok(None) => {
                let reason = format!("there is no file `{}`", short(&path));
                return Ok(Err(types::PluginError::InvalidInput(types::FieldFailure { field: "path".into(), reason })));
            }
            Err(e) => return Ok(Err(io_error(&path, &e))),
        };
        let available = size.saturating_sub(offset).min(u64::from(len));
        let mut buf = vec![0u8; usize::try_from(available).unwrap_or(0)];
        match self.source.read_at(&path, offset, &mut buf) {
            Ok(n) => {
                buf.truncate(n);
                Ok(Ok(buf))
            }
            Err(e) => Ok(Err(io_error(&path, &e))),
        }
    }

    fn size(&mut self, path: String) -> Reply<Option<u64>> {
        self.count()?;
        if let Err(refusal) = self.may_read(&path) {
            return Ok(Err(refusal));
        }
        Ok(self.source.size(&path).map_err(|e| io_error(&path, &e)))
    }

    fn resolve(&mut self, path: String) -> Reply<Option<String>> {
        self.count()?;
        if let Err(refusal) = self.may_read(&path) {
            return Ok(Err(refusal));
        }
        Ok(self.source.resolve(&path).map_err(|e| io_error(&path, &e)))
    }
}

impl model::Host for State {
    fn write(&mut self, bytes: Vec<u8>) -> Reply<()> {
        self.count()?;
        if bytes.len() as u64 > MAX_CHUNK_BYTES {
            return Ok(Err(self.poison_limit(Limit::ChunkSize, MAX_CHUNK_BYTES)));
        }
        if (self.model.len() as u64).saturating_add(bytes.len() as u64) > MAX_MODEL_BYTES {
            return Ok(Err(self.poison_limit(Limit::ModelSize, MAX_MODEL_BYTES)));
        }
        self.model.extend_from_slice(&bytes);
        Ok(Ok(()))
    }
}
