//! The file mirror of the rotary twins' pass lead (#7479): Rotary
//! Parallel's and Rotary Contour's `pass_lead` key. Additive: the key is
//! written only when a lead is set, so an absent key is the lead off, and
//! every older file loads, and resaves, unchanged (no version step, the
//! serde-default law). The kind name is the 2D Contour's (`LeadDto`'s
//! `tangential`); a kind the rotary law does not plan is refused at
//! parse by its name. Off has no spelling of its own: it is the absent
//! key (an MCP patch clears it with `null`).
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::*;

use crate::multiaxis::RotaryLead;

/// `pass_lead`, as written: `{"tangential": {"radius": 2.0}}`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RotaryLeadDto {
    Tangential { radius: f64 },
}

impl RotaryLeadDto {
    /// The key for `lead`: absent with the lead off.
    #[must_use]
    pub fn of(lead: RotaryLead) -> Option<Self> {
        match lead {
            RotaryLead::None => None,
            RotaryLead::Tangential { radius } => Some(RotaryLeadDto::Tangential { radius }),
        }
    }

    /// The lead the key states: absent is off.
    #[must_use]
    pub fn lead(key: Option<Self>) -> RotaryLead {
        match key {
            None => RotaryLead::None,
            Some(RotaryLeadDto::Tangential { radius }) => RotaryLead::Tangential { radius },
        }
    }
}
