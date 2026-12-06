//! The approval of a plugin: a SHA-256 hash over the exact manifest and component bytes, the package that
//! carries those bytes, and the grant record that approves one hash. A new plugin is off until the user
//! approves its exact hash; any change of a byte needs a new approval.
//! Provenance: FIPS 180-4 SHA-256 (through the RustCrypto `sha2` crate); the approval model of CamCraft's
//! plugin design (docs/decisions/4831-plugins-1-types.md), and the order of the hashed parts from SolidCraft's
//! published runtime documentation (docs/plugin-runtime.md, "Consent and identity"; MIT OR Apache-2.0).
//! The domain tag is CamCraft's own. The code is written fresh.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Limit, Limits, MAX_COMPONENT_BYTES, Manifest, PluginError, parse_manifest};

/// The first bytes of the hashed text. A new framing gets a new tag.
const DOMAIN: &[u8] = b"camcraft-plugin-approval-v1\0";

/// The approval hash of a package, as 64 lowercase hex digits. The hashed text is the domain tag, the
/// length of the manifest (8 bytes, little-endian), the manifest bytes and the component bytes: the order of
/// the parts that SolidCraft's published runtime documentation gives. The component is the last part, so
/// the manifest length is enough to make sure that no two (manifest, component) pairs give the same text.
pub fn approval_hash(manifest: &[u8], component: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(DOMAIN);
    hasher.update((manifest.len() as u64).to_le_bytes());
    hasher.update(manifest);
    hasher.update(component);
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// A plugin package as bytes: the manifest, the component and their approval hash. The bytes that were
/// hashed are the bytes that run.
#[derive(Debug, Clone)]
pub struct Package {
    pub manifest: Manifest,
    manifest_bytes: Vec<u8>,
    component_bytes: Vec<u8>,
    hash: String,
}

impl Package {
    /// Parses the manifest and checks the size of the component.
    pub fn new(manifest_bytes: Vec<u8>, component_bytes: Vec<u8>) -> Result<Package, PluginError> {
        let manifest = parse_manifest(&manifest_bytes)?;
        if component_bytes.len() as u64 > MAX_COMPONENT_BYTES {
            return Err(PluginError::LimitExceeded { limit: Limit::ComponentSize, allowed: MAX_COMPONENT_BYTES });
        }
        let hash = approval_hash(&manifest_bytes, &component_bytes);
        Ok(Package { manifest, manifest_bytes, component_bytes, hash })
    }

    pub fn manifest_bytes(&self) -> &[u8] {
        &self.manifest_bytes
    }

    pub fn component_bytes(&self) -> &[u8] {
        &self.component_bytes
    }

    /// The approval hash of these bytes.
    pub fn hash(&self) -> &str {
        &self.hash
    }
}

/// Granted limits. A missing value is the manifest's value; a value may only be the same or less.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitGrant {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuel: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mib: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_calls: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_kib: Option<u64>,
}

impl LimitGrant {
    pub fn get(&self, limit: Limit) -> Option<u64> {
        match limit {
            Limit::Fuel => self.fuel,
            Limit::Memory => self.memory_mib,
            Limit::Deadline => self.deadline_ms,
            Limit::HostCalls => self.host_calls,
            Limit::Stack => self.stack_kib,
            _ => None,
        }
    }
}

/// The user's approval of one plugin package, as stored in `<plugins>/.grants/<id>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub plugin_id: String,
    /// The approval hash of the exact package that the user approved.
    pub approved_hash: String,
    #[serde(default)]
    pub limits: LimitGrant,
    /// Read access to the folder of the input file. Only when the manifest asks for it.
    #[serde(default)]
    pub input_folder: bool,
}

/// What a run of an approved package gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effective {
    pub limits: Limits,
    pub input_folder: bool,
}

impl Grant {
    /// An approval of this exact package with the manifest's limits and no input folder.
    pub fn approve(package: &Package) -> Grant {
        Grant {
            plugin_id: package.manifest.id.clone(),
            approved_hash: package.hash().to_string(),
            limits: LimitGrant::default(),
            input_folder: false,
        }
    }

    /// True only for the exact hash that was approved.
    pub fn allows(&self, manifest_hash: &str) -> bool {
        self.approved_hash == manifest_hash
    }

    /// The limits and permissions that a run of `package` gets under this grant. Refuses a grant for
    /// another plugin, a package that changed after the approval, a granted limit over the manifest's
    /// value and an input folder that the manifest does not ask for.
    pub fn effective(&self, package: &Package) -> Result<Effective, PluginError> {
        if self.plugin_id != package.manifest.id {
            return Err(PluginError::PermissionDenied(format!(
                "the approval is for the plugin `{}`, not `{}`",
                self.plugin_id, package.manifest.id
            )));
        }
        if !self.allows(package.hash()) {
            return Err(PluginError::PermissionDenied(format!(
                "the plugin `{}` changed after it was approved; approve it again",
                package.manifest.id
            )));
        }
        let runtime = &package.manifest.runtime;
        if self.input_folder && !runtime.permissions.input_folder {
            return Err(PluginError::PermissionDenied("the manifest does not ask for the input folder".into()));
        }
        let limits = runtime.limits.narrowed(&self.limits)?;
        Ok(Effective { limits, input_folder: self.input_folder })
    }
}
