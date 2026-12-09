//! A strict reader for one JSON object of `plugin.json`: unknown fields are refused, a field that only
//! SolidCraft's manifest has is refused by name, and each refusal names the field by its path
//! (`runtime.entries[0].kind`).
//! Provenance: CamCraft's own manifest rules (docs/decisions/4831-plugins-1-types.md); RFC 8259 JSON values.

use serde_json::{Map, Value};

use crate::PluginError;

/// The fields of one object, with the path of the object for refusals.
pub(crate) struct Fields<'a> {
    object: &'a Map<String, Value>,
    at: String,
}

impl<'a> Fields<'a> {
    /// Refuses a field that is not in `known`.
    pub(crate) fn new(object: &'a Map<String, Value>, at: &str, known: &[&str]) -> Result<Fields<'a>, PluginError> {
        Fields::with_host_only(object, at, known, &[])
    }

    /// Refuses a field of `host_only` by name ("this host does not run `ui`"): a field that SolidCraft's
    /// manifest has and CamCraft does not run. Then refuses each other field that is not in `known`.
    pub(crate) fn with_host_only(
        object: &'a Map<String, Value>,
        at: &str,
        known: &[&str],
        host_only: &[&str],
    ) -> Result<Fields<'a>, PluginError> {
        let fields = Fields { object, at: at.to_string() };
        if let Some(field) = object.keys().find(|key| host_only.contains(&key.as_str())) {
            return Err(PluginError::manifest(fields.path(field), format!("this host does not run `{field}`")));
        }
        if let Some(unknown) = object.keys().find(|key| !known.contains(&key.as_str())) {
            return Err(PluginError::manifest(fields.path(unknown), "unknown field"));
        }
        Ok(fields)
    }

    /// The path of a field of this object.
    pub(crate) fn path(&self, key: &str) -> String {
        if self.at.is_empty() { key.to_string() } else { format!("{}.{key}", self.at) }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&'a Value> {
        self.object.get(key)
    }

    pub(crate) fn required(&self, key: &str) -> Result<&'a Value, PluginError> {
        self.get(key).ok_or_else(|| PluginError::manifest(self.path(key), "is missing"))
    }

    /// A required string of 1..=`max` characters with no control character.
    pub(crate) fn text(&self, key: &str, max: usize) -> Result<String, PluginError> {
        let value = self.required(key)?;
        text_value(value, &self.path(key), max)
    }

    /// An optional string, as for `text`; empty when it is missing.
    pub(crate) fn opt_text(&self, key: &str, max: usize) -> Result<String, PluginError> {
        match self.get(key) {
            None => Ok(String::new()),
            Some(value) => text_value(value, &self.path(key), max),
        }
    }

    pub(crate) fn opt_bool(&self, key: &str) -> Result<Option<bool>, PluginError> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(PluginError::manifest(self.path(key), "must be true or false")),
        }
    }

    pub(crate) fn opt_u64(&self, key: &str) -> Result<Option<u64>, PluginError> {
        match self.get(key) {
            None => Ok(None),
            Some(value) => value
                .as_u64()
                .map(Some)
                .ok_or_else(|| PluginError::manifest(self.path(key), "must be a whole number, 0 or more")),
        }
    }

    /// A required array of 1..=`max` items.
    pub(crate) fn array(&self, key: &str, max: usize) -> Result<&'a Vec<Value>, PluginError> {
        let items = self
            .required(key)?
            .as_array()
            .ok_or_else(|| PluginError::manifest(self.path(key), "must be an array"))?;
        if items.is_empty() || items.len() > max {
            return Err(PluginError::manifest(self.path(key), format!("must have 1 to {max} items")));
        }
        Ok(items)
    }

    /// An optional array of 0..=`max` items; empty when it is missing.
    pub(crate) fn opt_array(&self, key: &str, max: usize) -> Result<&'a [Value], PluginError> {
        match self.get(key) {
            None => Ok(&[]),
            Some(Value::Array(items)) if items.len() <= max => Ok(items),
            Some(_) => Err(PluginError::manifest(self.path(key), format!("must be an array of at most {max} items"))),
        }
    }

    /// An optional object, read with its own known fields.
    pub(crate) fn opt_object(&self, key: &str, known: &[&str]) -> Result<Option<Fields<'a>>, PluginError> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Object(object)) => Fields::new(object, &self.path(key), known).map(Some),
            Some(_) => Err(PluginError::manifest(self.path(key), "must be an object")),
        }
    }
}

/// A string of 1..=`max` characters with no control character.
pub(crate) fn text_value(value: &Value, path: &str, max: usize) -> Result<String, PluginError> {
    let text = value.as_str().ok_or_else(|| PluginError::manifest(path, "must be a string"))?;
    if text.is_empty() || text.chars().count() > max {
        return Err(PluginError::manifest(path, format!("must have 1 to {max} characters")));
    }
    if text.chars().any(char::is_control) {
        return Err(PluginError::manifest(path, "must not contain a control character"));
    }
    Ok(text.to_string())
}

/// A name of 1..=`max` lowercase letters, digits and hyphens, with no hyphen at the start or the end.
pub(crate) fn slug(value: &Value, path: &str, max: usize) -> Result<String, PluginError> {
    let text = value.as_str().ok_or_else(|| PluginError::manifest(path, "must be a string"))?;
    if !is_slug(text, max) {
        return Err(PluginError::manifest(
            path,
            format!("must be 1 to {max} lowercase letters, digits and hyphens, with no hyphen at the start or end"),
        ));
    }
    Ok(text.to_string())
}

/// True for 1..=`max` lowercase letters, digits and hyphens, with no hyphen at the start or the end.
pub(crate) fn is_slug(text: &str, max: usize) -> bool {
    let chars_ok = text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    !text.is_empty() && text.len() <= max && chars_ok && !text.starts_with('-') && !text.ends_with('-')
}
