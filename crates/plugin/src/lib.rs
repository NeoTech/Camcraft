//! camcraft-plugin - the types of CamCraft's WebAssembly plugin packages, with no runtime: the
//! `plugin.json` manifest and its strict parse, capabilities, run limits, the approval hash and grant
//! record, the loss report, the one error type, and the `camcraft:plugin` WIT file that a plugin component
//! is built against; and on disk, the read and install of a package folder, the stored approvals and the
//! install review.
//! Nothing here runs plugin code or touches a CamCraft document; `camcraft-plugin-wasm` runs a package.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-1-types.md). CamCraft owns the contract; it
//! has the shape of SolidCraft's published plugin system (MIT OR Apache-2.0) where that fits, and all code
//! here is written fresh.

mod approval;
mod entry;
mod error;
mod fields;
mod folder;
mod formats;
mod grants;
mod json_scan;
mod limits;
mod loss;
mod manifest;
mod review;
mod schema;
mod version;

pub use approval::{Effective, Grant, LimitGrant, Package, approval_hash};
pub use entry::{Entry, EntryKind, MAX_ENTRIES, MAX_EXTENSIONS, MAX_SLOTS, Slot, SlotKind};
pub use error::{Limit, PluginError};
pub use folder::{MANIFEST_FILE, install_copy, installed_dir, left_out, read_package};
pub use formats::ModelFormat;
pub use grants::{grant_path, read_grant, remove_grant, write_grant};
pub use limits::{MAX_CHUNK_BYTES, MAX_COMPONENT_BYTES, MAX_JSON_BYTES, MAX_MANIFEST_BYTES, MAX_MODEL_BYTES, Limits};
pub use loss::{LossItem, LossReport, LossSeverity, MAX_LOSS_ITEMS};
pub use manifest::{MAX_CAPABILITIES, Manifest, Permissions, Runtime, parse_manifest};
pub use review::{review, review_limits};
pub use schema::{Drawable, MAX_SCHEMA_PROPERTIES, drawable};
pub use version::{Capability, HOST_CAPABILITIES, Version, check_capability, host_serves};

/// True for a valid plugin id: 1 to 64 lowercase letters, digits and hyphens, with no hyphen at the start
/// or the end. A host can use an id as a folder name only after this check.
pub fn is_plugin_id(text: &str) -> bool {
    fields::is_slug(text, 64)
}

/// The WIT text of the `camcraft:plugin` package.
pub const WIT: &str = include_str!("../wit/plugin.wit");
/// The WIT package and its version.
pub const WIT_PACKAGE: &str = "camcraft:plugin@0.1.0";
/// The interfaces that a component of the `importer-plugin` world may import. No other import is linked.
pub const IMPORTER_IMPORTS: [&str; 6] = [
    "camcraft:plugin/types@0.1.0",
    "camcraft:plugin/log@0.1.0",
    "camcraft:plugin/control@0.1.0",
    "camcraft:plugin/clock@0.1.0",
    "camcraft:plugin/source@0.1.0",
    "camcraft:plugin/model@0.1.0",
];
/// The interface that a component of the `importer-plugin` world exports.
pub const IMPORTER_EXPORT: &str = "camcraft:plugin/importer@0.1.0";
