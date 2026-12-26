//! The rotary pass lead's digest bytes (#8079), for the stamp arms of
//! Rotary Flow, Rotary Guided and the rotary twins.
//!
//! Provenance: our own digest law.

use crate::multiaxis::RotaryLead;

use super::super::digest::w_tagged;

#[cfg(test)]
#[path = "lead_digest_tests.rs"]
mod tests;

/// A rotary pass lead behind `tag`: the half circle writes the bytes it
/// wrote before #8079 (the tag, then its radius bits, one byte stream),
/// so every saved op keeps its stamp; the tangent arc and the tangent
/// line add their own shape tag after `tag`; off adds no bytes.
pub(super) fn w_lead(h: &mut std::hash::DefaultHasher, tag: &[u8], lead: RotaryLead) {
    let shape: &[u8] = match lead {
        RotaryLead::None => return,
        RotaryLead::Tangential { .. } => b"",
        RotaryLead::TangentArc { .. } => b"-tangent-arc",
        RotaryLead::TangentLine { .. } => b"-tangent-line",
    };
    w_tagged(h, &[tag, shape].concat(), lead.size());
}
