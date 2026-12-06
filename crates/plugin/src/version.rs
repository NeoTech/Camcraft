//! Strict `major.minor.patch` versions and `name@major.minor` capabilities, and the host's capability table.
//! Provenance: the Semantic Versioning 2.0.0 core form (semver.org, numbers only); the capability rule of
//! CamCraft's plugin design (docs/decisions/4831-plugins-1-types.md).

use std::fmt;

use crate::PluginError;

/// A version `major.minor.patch`. Only digits; no leading zero; no pre-release or build part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    /// Parses `1.2.3`. Returns `None` for anything else (`1.2`, `01.2.3`, `1.2.3-rc1`, ` 1.2.3`).
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.split('.');
        let major = number(parts.next()?)?;
        let minor = number(parts.next()?)?;
        let patch = number(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Version { major, minor, patch })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// One decimal number of a version: digits only, no leading zero, fits in `u64`.
fn number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) || (text.len() > 1 && text.starts_with('0')) {
        return None;
    }
    text.parse().ok()
}

/// A capability `name@major.minor` that a plugin needs from the host.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Capability {
    pub name: String,
    pub major: u64,
    pub minor: u64,
}

impl Capability {
    /// Parses `formats@0.1`, or `formats@0.1.2`: a patch number can follow, and it does not change what
    /// the capability matches. The name is lowercase letters, digits and hyphens.
    pub fn parse(text: &str) -> Option<Capability> {
        let (name, version) = text.split_once('@')?;
        let valid_name = !name.is_empty()
            && name.len() <= 32
            && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !valid_name {
            return None;
        }
        let mut parts = version.split('.');
        let major = number(parts.next()?)?;
        let minor = number(parts.next()?)?;
        if let Some(patch) = parts.next() {
            number(patch)?;
        }
        if parts.next().is_some() {
            return None;
        }
        Some(Capability { name: name.to_string(), major, minor })
    }

    /// True when a host that has `self` can serve a plugin that needs `need`. While the major
    /// version is 0, each minor version can break the one before, so the minor must be equal.
    /// From 1.0, a host serves each older minor of the same major.
    pub fn serves(&self, need: &Capability) -> bool {
        if self.name != need.name || self.major != need.major {
            return false;
        }
        if self.major == 0 { self.minor == need.minor } else { need.minor <= self.minor }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}.{}", self.name, self.major, self.minor)
    }
}

/// The capabilities that this host has: `(name, major, minor)`. `formats@0.1` is the importer entries of
/// the `camcraft:plugin@0.1.0` WIT package, world `importer-plugin`.
pub const HOST_CAPABILITIES: &[(&str, u64, u64)] = &[("formats", 0, 1)];

/// True when this host serves `need`.
pub fn host_serves(need: &Capability) -> bool {
    check_capability(need).is_ok()
}

/// Checks that the host serves `need`. The refusal says what to update.
pub fn check_capability(need: &Capability) -> Result<(), PluginError> {
    let host = HOST_CAPABILITIES
        .iter()
        .map(|(name, major, minor)| Capability { name: (*name).to_string(), major: *major, minor: *minor });
    let mut known = None;
    for have in host {
        if have.serves(need) {
            return Ok(());
        }
        if have.name == need.name {
            known = Some(have);
        }
    }
    Err(PluginError::Unsupported(match known {
        Some(have) => format!(
            "the plugin needs {} {}.{}, and this CamCraft has {} {}.{}; update CamCraft or the plugin",
            need.name, need.major, need.minor, have.name, have.major, have.minor
        ),
        None => format!("the plugin needs the capability `{need}`, which this CamCraft does not have"),
    }))
}
