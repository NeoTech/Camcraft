//! Run limits of a plugin: the defaults, the ceilings for each entry kind and the hard limits.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-1-types.md); the default values are the ones
//! that SolidCraft's published plugin documentation (MIT OR Apache-2.0) gives, written fresh.

use serde_json::Value;

use crate::fields::Fields;
use crate::{EntryKind, Limit, PluginError};

/// The largest component file that a package can hold.
pub const MAX_COMPONENT_BYTES: u64 = 64 * 1024 * 1024;
/// The largest JSON text in or out of a run: the options, and the loss report.
pub const MAX_JSON_BYTES: u64 = 1024 * 1024;
/// The largest `plugin.json`.
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
/// The largest chunk that one `source.read` call gives or one `model.write` call takes.
pub const MAX_CHUNK_BYTES: u64 = 1024 * 1024;
/// The most model bytes that one importer run can write in all.
pub const MAX_MODEL_BYTES: u64 = 256 * 1024 * 1024;

/// The limits of one run. Each value is at least 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub fuel: u64,
    pub memory_mib: u64,
    pub deadline_ms: u64,
    pub host_calls: u64,
    pub stack_kib: u64,
}

impl Limits {
    /// The limits of a manifest that does not set them.
    pub const DEFAULT: Limits =
        Limits { fuel: 10_000_000, memory_mib: 64, deadline_ms: 5_000, host_calls: 256, stack_kib: 512 };

    /// The most that a manifest of this kind can ask for.
    pub fn ceiling(kind: EntryKind) -> Limits {
        match kind {
            EntryKind::Importer => Limits {
                fuel: 1_000_000_000_000,
                memory_mib: 4_096,
                deadline_ms: 600_000,
                host_calls: 1_048_576,
                // 16 MiB: SolidCraft's published note says that a real decoder needed about 16 MiB of stack.
                stack_kib: 16_384,
            },
        }
    }

    /// The value of one limit. `None` for a limit that is not part of a run (a size limit).
    pub fn get(&self, limit: Limit) -> Option<u64> {
        match limit {
            Limit::Fuel => Some(self.fuel),
            Limit::Memory => Some(self.memory_mib),
            Limit::Deadline => Some(self.deadline_ms),
            Limit::HostCalls => Some(self.host_calls),
            Limit::Stack => Some(self.stack_kib),
            _ => None,
        }
    }

    /// The five run limits, in manifest order.
    pub const RUN: [Limit; 5] = [Limit::Fuel, Limit::Memory, Limit::Deadline, Limit::HostCalls, Limit::Stack];

    fn set(&mut self, limit: Limit, value: u64) {
        match limit {
            Limit::Fuel => self.fuel = value,
            Limit::Memory => self.memory_mib = value,
            Limit::Deadline => self.deadline_ms = value,
            Limit::HostCalls => self.host_calls = value,
            Limit::Stack => self.stack_kib = value,
            _ => {}
        }
    }

    /// Reads `runtime.limits`. A missing object or field takes the default. A value of 0, or a
    /// value that is not a whole number, is refused; a value over the kind's ceiling is `OverCeiling`.
    pub(crate) fn parse(value: Option<&Value>, kind: EntryKind) -> Result<Limits, PluginError> {
        let mut limits = Limits::DEFAULT;
        let Some(value) = value else {
            return Ok(limits);
        };
        let object = value.as_object().ok_or_else(|| PluginError::manifest("runtime.limits", "must be an object"))?;
        let fields = Fields::new(object, "runtime.limits", &Limits::RUN.map(Limit::name))?;
        let ceiling = Limits::ceiling(kind);
        for limit in Limits::RUN {
            let Some(requested) = fields.opt_u64(limit.name())? else {
                continue;
            };
            if requested == 0 {
                return Err(PluginError::manifest(fields.path(limit.name()), "must be at least 1"));
            }
            let allowed = ceiling.get(limit).unwrap_or(0);
            if requested > allowed {
                return Err(PluginError::OverCeiling { limit, requested, allowed });
            }
            limits.set(limit, requested);
        }
        Ok(limits)
    }

    /// These limits narrowed by `narrow`: a value in `narrow` may only be the same or less.
    pub(crate) fn narrowed(&self, narrow: &crate::LimitGrant) -> Result<Limits, PluginError> {
        let mut out = *self;
        for limit in Limits::RUN {
            let Some(granted) = narrow.get(limit) else {
                continue;
            };
            let allowed = self.get(limit).unwrap_or(0);
            if granted > allowed {
                return Err(PluginError::OverCeiling { limit, requested: granted, allowed });
            }
            if granted == 0 {
                return Err(PluginError::PermissionDenied(format!("the approval gives {limit} 0")));
            }
            out.set(limit, granted);
        }
        Ok(out)
    }
}
