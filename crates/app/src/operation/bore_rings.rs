//! Provenance: original rule for #6535 - a Bore op bores the counterbore ring
//! that opens at the hole's mouth; plain cylinder geometry, no outside source.

use crate::drilling::{Counterbore, Hole};

/// Replace each stepped hole of a Bore op's fresh list by its counterbore
/// ring when the ring opens at the mouth (the narrow bore is left to a
/// Drill op). A stepped hole whose ring is at the far end, or that has
/// none to read, leaves the list and is named instead: boring "the hole"
/// would miss the ring (the `counterbore fold` refusal). Answers one
/// sentence per ring taken and one per hole left out, in list order.
pub(super) fn take_rings(holes: &mut Vec<Hole>, rings: &[Counterbore]) -> (Vec<String>, Vec<String>) {
    let (mut taken, mut left) = (Vec::new(), Vec::new());
    let near = |h: &Hole, c: &Counterbore| {
        (h.xy.x - c.xy.x).abs() <= 0.05 && (h.xy.y - c.xy.y).abs() <= 0.05 && (h.radius - c.hole_radius).abs() <= 1e-6
    };
    let mut kept = Vec::with_capacity(holes.len());
    for h in holes.drain(..) {
        if !h.stepped {
            kept.push(h);
            continue;
        }
        let ring = rings.iter().find(|c| near(&h, c));
        match ring {
            Some(c) if c.at_mouth && c.floor_z < c.entry_z => {
                taken.push(format!(
                    "the {:.3} mm counterbore at ({:.3}, {:.3}) is {:.3} mm deep over the {:.3} mm hole: bored as its own hole",
                    2.0 * c.radius,
                    c.xy.x,
                    c.xy.y,
                    c.entry_z - c.floor_z,
                    2.0 * c.hole_radius
                ));
                kept.push(Hole { xy: c.xy, radius: c.radius, entry_z: c.entry_z, floor_z: c.floor_z, through: false, stepped: false });
            }
            Some(c) => left.push(format!(
                "the {:.3} mm hole at ({:.3}, {:.3}) has a {:.3} mm ring that does not open at its mouth: a Bore from this side would miss it - machine it from the other side's setup",
                2.0 * c.hole_radius,
                h.xy.x,
                h.xy.y,
                2.0 * c.radius
            )),
            None => left.push(format!(
                "the {:.3} mm hole at ({:.3}, {:.3}) is stepped and its ring could not be read: a Bore would miss the ring",
                2.0 * h.radius,
                h.xy.x,
                h.xy.y
            )),
        }
    }
    *holes = kept;
    (taken, left)
}
