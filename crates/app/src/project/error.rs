//! Why a project file does not open or save (split from `file.rs`, **400-line files**).
//! Provenance: our own file format; no vendor material.

use super::PROJECT_VERSION;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("unsupported project version {0} (this build writes {PROJECT_VERSION})")]
    UnsupportedVersion(u32),
    #[error("malformed project file: {0}")]
    Corrupt(String),
    /// #329: an older file whose operations measured from different work
    /// offsets inside one setup - opening it would re-point a zero.
    #[error(
        "work offsets disagree - since project v52 a setup's work offset is program zero for \
         every operation in it, and opening this file would silently re-point an operation. \
         Make each setup's operations measure from one offset (in the release that wrote the \
         file), then reopen:\n{0}"
    )]
    WorkOffsetConflict(String),
    /// #7712: an operation whose payload this build cannot read - a format
    /// version, a stage or a port it does not know.
    #[error("operation '{operation}': {why}")]
    UnsupportedOperation { operation: String, why: String },
}
