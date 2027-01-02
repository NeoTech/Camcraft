//! The stepover a NEW 2D Pocket starts with for its tool (#8894). The seed
//! of the kind is 3.0 mm; #8540 refuses a 2D Pocket stepover wider than the
//! tip clears, so a 6 mm bull-nose with a 1 mm corner radius (a 4 mm flat)
//! started refused: 3.0 mm is not over half the diameter, so Auto lays the
//! rings there, and the rings stop at half the flat (2.0 mm).
//!
//! The limit of Auto depends on the stepover itself, so a clamp to the row
//! limit can land back in the ring tier. Each candidate is therefore judged
//! by `waterline_reach::check` itself, not by a number of its own: the seed
//! held to the tool diameter (the planner's reach for Auto, which a small
//! flat mill like `EM-0200-2FL` passed the check over), then the rows' cap,
//! then the rings' cap. The first one the check accepts
//! is the seed; if none is (a tool with no usable diameter), the seed stays.
//! Only a new operation is seeded: a loaded or edited one never reaches this.
//!
//! Provenance: our own rule over `waterline_reach`; the idea of clamping at
//! seed time is #8860's `seed_stepover_for_tool` for the 3D kinds.

use crate::operation::waterline_reach::{check, floor_um, limit};
use crate::operation::OpParams;
use crate::tools::Tool;

/// Seeds the stepover of a new 2D Pocket to one that its `tool` accepts.
/// A no-op for every other kind, and when the seed is already accepted
/// (`EM-0600-4FL` keeps 3.0 mm).
pub fn seed_pocket2d_stepover_for_tool(params: &mut OpParams, tool: &Tool) {
    let OpParams::Pocket { stepover, .. } = params else { return };
    let seed = *stepover;
    let d = tool.diameter;
    if !(d.is_finite() && d > 0.0) {
        return;
    }
    let l = limit(tool);
    let candidates = [seed.min(d), seed.min(l * 2.0).min(d), seed.min(l).min(d * 0.5)];
    for c in candidates {
        let c = if c == seed { c } else { floor_um(c) };
        if !(c.is_finite() && c > 0.0) {
            continue;
        }
        let mut probe = params.clone();
        if let OpParams::Pocket { stepover, .. } = &mut probe {
            *stepover = c;
        }
        if check(tool, &probe).is_ok() {
            if let OpParams::Pocket { stepover, .. } = params {
                *stepover = c;
            }
            return;
        }
    }
}

#[cfg(test)]
#[path = "pocket2d_seed_tests.rs"]
mod tests;
