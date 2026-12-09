//! The loss report: what an importer did not carry over. The importer returns it as the JSON result of
//! `import-file`; the host checks it here and shows it to the user.
//! Provenance: the loss report shape of SolidCraft's published plugin documentation (docs/plugins.md,
//! "Importers"; MIT OR Apache-2.0): summary, items (severity, title, subject, message, code) and details.
//! Written fresh for CamCraft.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Limit, MAX_JSON_BYTES, PluginError};

/// The most items in one loss report.
pub const MAX_LOSS_ITEMS: usize = 4096;

/// How bad one loss is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LossSeverity {
    /// Kept, with a note.
    Info,
    /// Carried over in a lesser form.
    Degraded,
    /// Left out.
    Dropped,
}

/// One thing that the importer did not carry over as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LossItem {
    pub severity: LossSeverity,
    /// The kind of loss in the user's words, the same for each item of that kind. Can be empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// What the item is about: a body, a face, a layer. Can be empty.
    #[serde(default)]
    pub subject: String,
    /// What happened, 1 to 1,024 characters.
    pub message: String,
    /// The importer's own stable code for this kind of loss. Can be empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub code: String,
}

/// What an importer returns besides the model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LossReport {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub items: Vec<LossItem>,
    /// The importer's own data, kept for programs. The host does not read it.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub details: Value,
}

impl LossReport {
    /// Reads and checks the JSON text that the importer returned: at most 1 MiB, one JSON object of this
    /// shape with no other field, at most 4,096 items, and short texts with no control characters.
    pub fn parse(text: &str) -> Result<LossReport, PluginError> {
        if text.len() as u64 > MAX_JSON_BYTES {
            return Err(PluginError::LimitExceeded { limit: Limit::JsonSize, allowed: MAX_JSON_BYTES });
        }
        let invalid = |e: serde_json::Error| PluginError::InvalidInput(format!("the loss report is not valid: {e}"));
        // Read as a value first: serde would also read a struct from a JSON array.
        let value: Value = serde_json::from_str(text).map_err(invalid)?;
        if !value.is_object() {
            return Err(PluginError::InvalidInput("the loss report is not valid: it must be a JSON object".into()));
        }
        let report: LossReport = serde_json::from_value(value).map_err(invalid)?;
        if report.items.len() > MAX_LOSS_ITEMS {
            return Err(PluginError::LimitExceeded { limit: Limit::LossItems, allowed: MAX_LOSS_ITEMS as u64 });
        }
        check_text(&report.summary, 0, 240, "summary")?;
        for (i, item) in report.items.iter().enumerate() {
            check_text(&item.message, 1, 1024, &format!("items[{i}].message"))?;
            check_text(&item.title, 0, 120, &format!("items[{i}].title"))?;
            check_text(&item.subject, 0, 256, &format!("items[{i}].subject"))?;
            check_text(&item.code, 0, 128, &format!("items[{i}].code"))?;
        }
        Ok(report)
    }
}

/// A text of `min..=max` characters with no control character.
fn check_text(text: &str, min: usize, max: usize, field: &str) -> Result<(), PluginError> {
    let count = text.chars().count();
    if count < min || count > max || text.chars().any(char::is_control) {
        return Err(PluginError::InvalidInput(format!(
            "the loss report is not valid: {field} must have {min} to {max} characters and no control character"
        )));
    }
    Ok(())
}
