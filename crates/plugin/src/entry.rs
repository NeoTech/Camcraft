//! One entry of a plugin (`runtime.entries[i]`): its kind, file extensions, result formats, label, input
//! schema with its property order, `file_first` and slots.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-1-types.md); the entry field names and
//! shapes are those of SolidCraft's published plugin manifest (docs/plugins.md; MIT OR Apache-2.0), and
//! `formats` is CamCraft's own field. Written fresh.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::fields::{Fields, slug, text_value};
use crate::json_scan::KeyOrders;
use crate::schema::{self, Drawable};
use crate::{ModelFormat, PluginError};

/// The most entries in one plugin.
pub const MAX_ENTRIES: usize = 32;
/// The most file extensions of one entry.
pub const MAX_EXTENSIONS: usize = 32;
/// The most slots of one entry.
pub const MAX_SLOTS: usize = 16;

/// What an entry does. Version 1 runs importers only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// Reads a file that the user chose and gives a model.
    Importer,
}

impl EntryKind {
    pub fn name(self) -> &'static str {
        match self {
            EntryKind::Importer => "importer",
        }
    }

    /// The capability that an entry of this kind needs.
    pub fn capability(self) -> &'static str {
        match self {
            EntryKind::Importer => "formats",
        }
    }
}

/// One entry of the manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub kind: EntryKind,
    /// File extensions, lowercase, without the dot (`off`, `ply`).
    pub extensions: Vec<String>,
    /// The name of the entry in the user interface. Empty: the plugin's name (`Manifest::label_of`).
    pub label: String,
    /// The JSON Schema of the options, as the manifest gives it.
    pub input_schema: Value,
    pub drawable: Drawable,
    /// Property names in their declared order, by the JSON Pointer of their object schema ("" is the root).
    pub input_property_order: BTreeMap<String, Vec<String>>,
    /// Choose the file first, then show the options.
    pub file_first: bool,
    /// Where the entry shows in the user interface.
    pub slots: Vec<Slot>,
    /// The formats that the importer can give through `model.write`.
    pub formats: Vec<ModelFormat>,
}

/// Where an entry asks to show. The host decides which slot names exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    Menu,
    Ribbon,
}

/// One slot of an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub kind: SlotKind,
    pub name: String,
    pub label: Option<String>,
}

const ENTRY_FIELDS: [&str; 10] = [
    "name",
    "kind",
    "extensions",
    "formats",
    "label",
    "effect",
    "input_schema",
    "input_property_order",
    "file_first",
    "slots",
];
/// Entry fields of SolidCraft's manifest that this host does not run.
const ENTRY_HOST_ONLY: [&str; 4] = ["dialog_hook", "job", "model_group", "needs_plugin_data"];
const SLOT_FIELDS: [&str; 3] = ["kind", "name", "label"];

/// Reads `runtime.entries`: 1..=32 entries with distinct names, all of one kind.
pub(crate) fn parse_entries(runtime: &Fields<'_>, orders: &KeyOrders) -> Result<Vec<Entry>, PluginError> {
    let items = runtime.array("entries", MAX_ENTRIES)?;
    let mut entries: Vec<Entry> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let at = format!("{}[{i}]", runtime.path("entries"));
        let pointer = format!("/runtime/entries/{i}/input_schema");
        let entry = parse_entry(item, &at, &pointer, orders)?;
        if entries.iter().any(|e| e.name == entry.name) {
            return Err(PluginError::manifest(format!("{at}.name"), format!("`{}` is used two times", entry.name)));
        }
        if let Some(first) = entries.first()
            && first.kind != entry.kind
        {
            return Err(PluginError::manifest(format!("{at}.kind"), "all entries of one plugin must have the same kind"));
        }
        entries.push(entry);
    }
    Ok(entries)
}

fn parse_entry(value: &Value, at: &str, pointer: &str, orders: &KeyOrders) -> Result<Entry, PluginError> {
    let object = value.as_object().ok_or_else(|| PluginError::manifest(at, "must be an object"))?;
    let fields = Fields::with_host_only(object, at, &ENTRY_FIELDS, &ENTRY_HOST_ONLY)?;
    let name = slug(fields.required("name")?, &fields.path("name"), 64)?;
    let kind = parse_kind(fields.required("kind")?, &fields.path("kind"))?;
    check_effect(&fields)?;
    let extensions = parse_extensions(&fields)?;
    let formats = parse_formats(&fields)?;
    let label = fields.opt_text("label", 80)?;
    let schema_path = fields.path("input_schema");
    let input_schema = match fields.get("input_schema") {
        None => serde_json::json!({ "type": "object", "properties": {} }),
        Some(schema @ Value::Object(_)) => schema.clone(),
        Some(_) => return Err(PluginError::manifest(&schema_path, "must be a JSON object")),
    };
    schema::check_annotations(&input_schema, &schema_path)?;
    let drawable = schema::drawable(&input_schema);
    let order_path = fields.path("input_property_order");
    let input_property_order = match fields.get("input_property_order") {
        None => schema::declared_order(&input_schema, pointer, orders),
        Some(given) => schema::checked_order(&input_schema, given, &order_path)?,
    };
    let file_first = fields.opt_bool("file_first")?.unwrap_or(false);
    let slots = parse_slots(&fields)?;
    Ok(Entry { name, kind, extensions, label, input_schema, drawable, input_property_order, file_first, slots, formats })
}

fn parse_kind(value: &Value, path: &str) -> Result<EntryKind, PluginError> {
    let kind = value.as_str().ok_or_else(|| PluginError::manifest(path, "must be a string"))?;
    match kind {
        "importer" => Ok(EntryKind::Importer),
        // Kinds that later issues add: named, so that a package for one is told "not yet".
        "command" | "exporter" | "machine" => Err(PluginError::manifest(
            path,
            format!("this host does not run `{kind}` entries; the only kind is `importer`"),
        )),
        other => Err(PluginError::manifest(
            path,
            format!("`{other}` is not a kind that this CamCraft runs; the only kind is `importer`"),
        )),
    }
}

/// An importer's effect is `open`: it opens a file as a new model. The field may say so; any other
/// effect is a command effect, which this host does not run.
fn check_effect(fields: &Fields<'_>) -> Result<(), PluginError> {
    let path = fields.path("effect");
    match fields.get("effect") {
        None => Ok(()),
        Some(Value::String(effect)) if effect == "open" => Ok(()),
        Some(Value::String(effect)) => Err(PluginError::manifest(
            path,
            format!("this host does not run the effect `{}`; an importer's effect is `open`", short(effect)),
        )),
        Some(_) => Err(PluginError::manifest(path, "must be a string")),
    }
}

/// At most 32 characters of a text from the manifest, for a refusal.
fn short(text: &str) -> String {
    text.chars().take(32).collect()
}

fn parse_extensions(fields: &Fields<'_>) -> Result<Vec<String>, PluginError> {
    let items = fields.array("extensions", MAX_EXTENSIONS)?;
    let mut out: Vec<String> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let path = format!("{}[{i}]", fields.path("extensions"));
        let text = item.as_str().ok_or_else(|| PluginError::manifest(&path, "must be a string"))?;
        if text.starts_with('.') {
            return Err(PluginError::manifest(&path, "write the extension without the dot"));
        }
        let ok = !text.is_empty()
            && text.len() <= 16
            && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if !ok {
            return Err(PluginError::manifest(&path, "must be 1 to 16 lowercase letters and digits"));
        }
        if out.iter().any(|e| e == text) {
            return Err(PluginError::manifest(&path, format!("`{text}` is used two times")));
        }
        out.push(text.to_string());
    }
    Ok(out)
}

/// `formats`: 1 to 4 distinct names of `ModelFormat`.
fn parse_formats(fields: &Fields<'_>) -> Result<Vec<ModelFormat>, PluginError> {
    let items = fields.array("formats", ModelFormat::ALL.len())?;
    let mut out: Vec<ModelFormat> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let path = format!("{}[{i}]", fields.path("formats"));
        let text = item.as_str().ok_or_else(|| PluginError::manifest(&path, "must be a string"))?;
        let format = ModelFormat::parse(text).ok_or_else(|| {
            PluginError::manifest(
                &path,
                format!("`{}` is not a format that CamCraft reads; use {}", short(text), ModelFormat::names()),
            )
        })?;
        if out.contains(&format) {
            return Err(PluginError::manifest(&path, format!("`{format}` is used two times")));
        }
        out.push(format);
    }
    Ok(out)
}

/// `slots`: at most 16 objects `{kind: menu | ribbon, name, label?}`.
fn parse_slots(fields: &Fields<'_>) -> Result<Vec<Slot>, PluginError> {
    let items = fields.opt_array("slots", MAX_SLOTS)?;
    if !items.iter().all(Value::is_object) {
        return Err(PluginError::manifest(fields.path("slots"), format!("must be an array of at most {MAX_SLOTS} objects")));
    }
    let mut out = Vec::with_capacity(items.len());
    for (i, object) in items.iter().filter_map(Value::as_object).enumerate() {
        let at = format!("{}[{i}]", fields.path("slots"));
        let slot = Fields::with_host_only(object, &at, &SLOT_FIELDS, &["model_group"])?;
        let kind = match slot.required("kind")?.as_str() {
            Some("menu") => SlotKind::Menu,
            Some("ribbon") => SlotKind::Ribbon,
            _ => return Err(PluginError::manifest(slot.path("kind"), "must be `menu` or `ribbon`")),
        };
        let name = slot.text("name", 80)?;
        let label = match slot.get("label") {
            None => None,
            Some(value) => Some(text_value(value, &slot.path("label"), 80)?),
        };
        out.push(Slot { kind, name, label });
    }
    Ok(out)
}
