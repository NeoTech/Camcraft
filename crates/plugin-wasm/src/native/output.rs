//! What an importer run gives back, and the checks of the plugin's result before the host accepts it: a
//! model was written, and the loss report is a valid JSON object of at most 1 MiB. The format of the model
//! bytes is found and read by CamCraft's import path, which judges them as it judges each import.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-2-wasm-host.md). Written fresh.

use camcraft_plugin::{LossReport, PluginError};

use super::bindings::camcraft::plugin::types;
use super::host::short;

/// The level of one log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// One line that the plugin wrote to the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub level: LogLevel,
    pub text: String,
}

/// The result of one importer run.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportOutput {
    /// The bytes that the plugin wrote through `model.write`, in order: one STEP, STL, OBJ or `.sc` file.
    pub model: Vec<u8>,
    /// What the plugin did not carry over.
    pub loss_report: LossReport,
    pub log: Vec<LogLine>,
}

/// Checks the plugin's result and makes the output.
pub(crate) fn accept(report: &str, model: Vec<u8>, log: Vec<LogLine>) -> Result<ImportOutput, PluginError> {
    let loss_report = LossReport::parse(report)?;
    if model.is_empty() {
        return Err(PluginError::InvalidInput("the plugin wrote no model".into()));
    }
    Ok(ImportOutput { model, loss_report, log })
}

/// The host error for an error that the plugin gives.
pub(crate) fn guest_error(error: types::PluginError) -> PluginError {
    match error {
        types::PluginError::PermissionDenied(t) => PluginError::PermissionDenied(short(&t)),
        types::PluginError::LimitExceeded(t) => {
            PluginError::ImportFailed(format!("the plugin stopped at a limit: {}", short(&t)))
        }
        types::PluginError::InvalidManifest(f) => {
            PluginError::InvalidManifest { field: short(&f.field), why: short(&f.reason) }
        }
        types::PluginError::InvalidInput(f) if f.field.is_empty() => PluginError::InvalidInput(short(&f.reason)),
        types::PluginError::InvalidInput(f) => {
            PluginError::InvalidInput(format!("{}: {}", short(&f.field), short(&f.reason)))
        }
        types::PluginError::Trap(t) => PluginError::Trap(short(&t)),
        types::PluginError::Cancelled => PluginError::Cancelled,
        types::PluginError::Unsupported(t) => PluginError::Unsupported(short(&t)),
    }
}
