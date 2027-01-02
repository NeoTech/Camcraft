//! Issue #8165: what the post's refusal of a rotary operation says of a cut
//! past the finish surface: the depth that the operation allows, in the unit
//! of the document, and a way out that was run on real jobs (the edges of
//! keyways, `docs/decisions/8165-rotary-flute-facets.md`). A smaller tool is
//! not named: it made those cuts more. Our own words.

use flecs_ecs::prelude::World;

use crate::verify::Warning;

use super::{OpParams, Operation};

/// The words after a [`Warning::Gouge`] of Rotary Contour or Rotary Parallel;
/// the empty string for every other finding and kind.
pub(super) fn allowed(world: &World, w: &Warning, op: &Operation) -> String {
    if !matches!(w, Warning::Gouge { .. }) {
        return String::new();
    }
    let (tolerance, leave) = match &op.params {
        OpParams::RotaryContour { tolerance, .. } => (*tolerance, ""),
        OpParams::RotaryParallel { tolerance, stock_to_leave, .. } if *stock_to_leave <= 0.0 => (*tolerance, ", or set a Stock to leave"),
        OpParams::RotaryParallel { tolerance, .. } => (*tolerance, ""),
        _ => return String::new(),
    };
    let unit = crate::units::of(world);
    let allows = format!("{} {}", crate::units::len(tolerance, unit, 3), unit.suffix());
    format!(" - deeper than the Cusp height of {allows} allows: raise the Cusp height if the part may keep a deeper cut{leave}")
}
