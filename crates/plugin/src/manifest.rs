//! `plugin.json`: the manifest types and the strict parse. A key given two times, an unknown field and a
//! field that only SolidCraft's manifest has are refused, and each refusal names its field.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-1-types.md); the field names and shapes are
//! those of SolidCraft's published plugin manifest (docs/plugins.md, crates/craft-plugin; MIT OR
//! Apache-2.0), so that a plugin moves between the two hosts with small changes. Written fresh.

use serde_json::{Map, Value};

use crate::entry::parse_entries;
use crate::fields::{Fields, slug};
use crate::json_scan::{self, KeyOrders};
use crate::version::{check_capability, host_serves};
use crate::{Capability, Entry, EntryKind, Limit, Limits, MAX_MANIFEST_BYTES, PluginError, Version};

/// The most capabilities in each of `capabilities` and `optional_capabilities`.
pub const MAX_CAPABILITIES: usize = 16;

/// A parsed `plugin.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// 1..=64 lowercase letters, digits and hyphens. The package folder has this name.
    pub id: String,
    pub name: String,
    pub version: Version,
    pub description: String,
    /// The oldest CamCraft version that can run the plugin. `None`: no minimum.
    pub min_host_version: Option<Version>,
    pub capabilities: Vec<Capability>,
    /// Capabilities that the plugin can do without. The host gives the ones that it serves.
    pub optional_capabilities: Vec<Capability>,
    /// Free JSON metadata. The host does not read it.
    pub extensions: Map<String, Value>,
    pub runtime: Runtime,
}

/// The `runtime` block: the component, its entries, its limits and its permissions.
#[derive(Debug, Clone, PartialEq)]
pub struct Runtime {
    /// The file name of the component in the package folder, for example `importer.wasm`.
    pub module: String,
    pub entries: Vec<Entry>,
    pub limits: Limits,
    pub permissions: Permissions,
}

/// What the plugin asks to be given. There is no network permission: `net` can only be false.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Permissions {
    /// Read the files next to the chosen input file (for example the parts of an assembly).
    pub input_folder: bool,
}

impl Manifest {
    /// The kind of all entries. The parse makes sure that there is one kind.
    pub fn kind(&self) -> EntryKind {
        self.runtime.entries.first().map_or(EntryKind::Importer, |e| e.kind)
    }

    /// The entry with this name.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.runtime.entries.iter().find(|e| e.name == name)
    }

    /// The label of an entry: its own, or the plugin's name when it has none.
    pub fn label_of<'a>(&'a self, entry: &'a Entry) -> &'a str {
        if entry.label.is_empty() { &self.name } else { &entry.label }
    }

    /// The required capabilities, then the optional ones that this host serves.
    pub fn granted_capabilities(&self) -> Vec<Capability> {
        let optional = self.optional_capabilities.iter().filter(|c| host_serves(c));
        self.capabilities.iter().chain(optional).cloned().collect()
    }

    /// Refuses a plugin that needs a newer CamCraft than `host`.
    pub fn check_host(&self, host: Version) -> Result<(), PluginError> {
        if let Some(need) = self.min_host_version
            && need > host
        {
            return Err(PluginError::Unsupported(format!(
                "the plugin needs CamCraft {need} or newer, and this is CamCraft {host}"
            )));
        }
        Ok(())
    }
}

const TOP_FIELDS: [&str; 9] = [
    "id",
    "name",
    "version",
    "description",
    "min_host_version",
    "capabilities",
    "optional_capabilities",
    "extensions",
    "runtime",
];
/// Top-level fields of SolidCraft's manifest that this host does not run.
const TOP_HOST_ONLY: [&str; 3] = ["shaders", "themes", "updates"];
const RUNTIME_FIELDS: [&str; 4] = ["module", "entries", "limits", "permissions"];
/// `runtime` fields of SolidCraft's manifest that this host does not run. An empty `commands` list is
/// accepted: it asks for nothing.
const RUNTIME_HOST_ONLY: [&str; 5] = ["commands", "listeners", "ribbon_groups", "ui", "data_format"];
const PERMISSION_FIELDS: [&str; 2] = ["net", "input_folder"];

/// Parses `plugin.json`. Refuses a file over 64 KiB, a file that is not one JSON object, a key given two
/// times, an unknown field, a field that only SolidCraft runs, a wrong value, an entry kind other than
/// `importer`, a network permission, a limit over its ceiling and a capability that this host does not have.
pub fn parse_manifest(bytes: &[u8]) -> Result<Manifest, PluginError> {
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(PluginError::LimitExceeded { limit: Limit::ManifestSize, allowed: MAX_MANIFEST_BYTES });
    }
    let (root, orders) = json_scan::read(bytes)?;
    let object = root.as_object().ok_or_else(|| PluginError::manifest("plugin.json", "must be a JSON object"))?;
    let top = Fields::with_host_only(object, "", &TOP_FIELDS, &TOP_HOST_ONLY)?;
    let id = slug(top.required("id")?, "id", 64)?;
    let name = top.text("name", 80)?;
    let version = version_field(&top, "version")?;
    let description = top.opt_text("description", 240)?;
    let min_host_version = match top.get("min_host_version") {
        None => None,
        Some(_) => Some(version_field(&top, "min_host_version")?),
    };
    let (capabilities, optional_capabilities) = capabilities(&top)?;
    let extensions = match top.get("extensions") {
        None => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err(PluginError::manifest("extensions", "must be a JSON object")),
    };
    let runtime = runtime(&top, &orders)?;
    let manifest = Manifest {
        id,
        name,
        version,
        description,
        min_host_version,
        capabilities,
        optional_capabilities,
        extensions,
        runtime,
    };
    let need = manifest.kind().capability();
    if !manifest.capabilities.iter().any(|c| c.name == need) {
        let kind = manifest.kind().name();
        return Err(PluginError::manifest(
            "capabilities",
            format!("an {kind} plugin must list the `{need}` capability in `capabilities`"),
        ));
    }
    Ok(manifest)
}

fn version_field(top: &Fields<'_>, key: &str) -> Result<Version, PluginError> {
    let text = top.text(key, 32)?;
    Version::parse(&text)
        .ok_or_else(|| PluginError::manifest(top.path(key), "must be major.minor.patch, for example 1.0.0"))
}

/// Reads `capabilities` (1..=16, each served by this host) and `optional_capabilities` (0..=16, kept as
/// they are; the host gives only the ones that it serves). A name is listed one time across both lists.
fn capabilities(top: &Fields<'_>) -> Result<(Vec<Capability>, Vec<Capability>), PluginError> {
    let required = top.array("capabilities", MAX_CAPABILITIES)?;
    let optional = top.opt_array("optional_capabilities", MAX_CAPABILITIES)?;
    let mut seen: Vec<Capability> = Vec::with_capacity(required.len() + optional.len());
    for (key, items) in [("capabilities", required.as_slice()), ("optional_capabilities", optional)] {
        for (i, item) in items.iter().enumerate() {
            let path = format!("{key}[{i}]");
            let capability = item
                .as_str()
                .and_then(Capability::parse)
                .ok_or_else(|| PluginError::manifest(&path, "must be name@major.minor, for example formats@0.1"))?;
            if seen.iter().any(|c| c.name == capability.name) {
                return Err(PluginError::manifest(&path, format!("`{}` is listed two times", capability.name)));
            }
            seen.push(capability);
        }
    }
    let optional = seen.split_off(required.len());
    for capability in &seen {
        check_capability(capability)?;
    }
    Ok((seen, optional))
}

fn runtime(top: &Fields<'_>, orders: &KeyOrders) -> Result<Runtime, PluginError> {
    let object = top
        .required("runtime")?
        .as_object()
        .ok_or_else(|| PluginError::manifest("runtime", "must be an object"))?;
    // An empty `commands` list asks for no app command, so a port from SolidCraft can keep it.
    let without_commands;
    let object = match object.get("commands") {
        Some(Value::Array(items)) if items.is_empty() => {
            without_commands = {
                let mut copy = object.clone();
                copy.remove("commands");
                copy
            };
            &without_commands
        }
        _ => object,
    };
    let runtime = Fields::with_host_only(object, "runtime", &RUNTIME_FIELDS, &RUNTIME_HOST_ONLY)?;
    let module = module(&runtime)?;
    let entries = parse_entries(&runtime, orders)?;
    let kind = entries.first().map_or(EntryKind::Importer, |e| e.kind);
    let limits = Limits::parse(runtime.get("limits"), kind)?;
    let mut permissions = Permissions::default();
    if let Some(asked) = runtime.opt_object("permissions", &PERMISSION_FIELDS)? {
        if asked.opt_bool("net")? == Some(true) {
            return Err(PluginError::manifest(asked.path("net"), "a plugin never gets network access"));
        }
        permissions.input_folder = asked.opt_bool("input_folder")?.unwrap_or(false);
    }
    Ok(Runtime { module, entries, limits, permissions })
}

/// One lowercase `.wasm` file name: letters, digits, `_` and `-`, no folder part.
fn module(runtime: &Fields<'_>) -> Result<String, PluginError> {
    let path = runtime.path("module");
    let text = runtime
        .required("module")?
        .as_str()
        .ok_or_else(|| PluginError::manifest(&path, "must be a string"))?;
    let stem = text.strip_suffix(".wasm").unwrap_or("");
    let ok = !stem.is_empty()
        && text.len() <= 64
        && stem.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if !ok {
        return Err(PluginError::manifest(
            path,
            "must be one lowercase file name that ends in .wasm, with no folder part",
        ));
    }
    Ok(text.to_string())
}
