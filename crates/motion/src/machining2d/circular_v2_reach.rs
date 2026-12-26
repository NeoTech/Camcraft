//! The whole tool of the V2 Circular (#4888) against the wall that stands
//! beside it and against the fixtures.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`;
//! the reach of a disc whose centre stays in a circle is elementary plane
//! geometry.

use super::{CircularV2Job, refuse};
use crate::machining2d::CircularParams;
use crate::machining2d::face::GenError;

/// The whole tool against the wall that stands beside it: each bite within the flute, and each band above the flute that
/// goes down to the top of the stock no wider than the cutter: contact counts, as in the shared shank law. The
/// stock is taken as solid up to the highest top that the band can reach, so a rib beside a hole that was faced lower is
/// never missed.
pub(super) fn assembly(job: &CircularV2Job<'_>, levels: &[(f64, f64)], r: f64) -> Result<(), GenError> {
    let Some(flute) = &job.flute else { return Err(refuse("needs the flute of the tool: its length is the usable edge, and none is known")) };
    for &(z, top) in levels {
        if top - z > flute.hi + 1e-6 {
            return Err(refuse(&format!("cannot cut a level of {:.3} mm at Z{z:.3}: it is deeper than the flute ({:.3} mm)", top - z, flute.hi)));
        }
        if let Some((b, stock)) = job.reached().find(|(b, stock)| z + b.lo <= stock + 1e-6 && b.r > r + 1e-6) {
            return Err(refuse(&format!(
                "cannot cut at Z{z:.3}: the {} (Ø{:.1}) is {:.3} mm too wide for the hole, from Z{:.3} up, and the stock beside the hole stands up to Z{:.3}",
                b.name, 2.0 * b.r, b.r - r, z + b.lo, stock
            )));
        }
    }
    Ok(())
}

/// The first fixture in the reach of a band: the tool centre goes up to `rc` from the centre, at each height from the
/// floor to the clearance plane. Contact counts (but the tip may run on the plane of what lies under the floor), and a clamp over the floor is as much in the way as one beside it.
pub(super) fn steel(p: &CircularParams, job: &CircularV2Job<'_>, rc: f64) -> Result<(), GenError> {
    let c = p.center;
    for o in job.obstacles {
        let [x0, y0, _, x1, y1, top] = o.bx;
        let gap = (x0 - c.x).max(c.x - x1).max(0.0).hypot((y0 - c.y).max(c.y - y1).max(0.0));
        let hit = job.flute.iter().chain(job.bands).find(|b| (p.bottom_z + b.lo < top - 1e-6 || (b.lo > 0.0 && p.bottom_z + b.lo <= top + 1e-6)) && gap <= rc + b.r + 1e-6);
        // A box with a side that is no number hides nothing: it is a hit.
        if let Some(b) = hit.or_else(|| job.flute.as_ref().filter(|_| !o.bx.iter().all(|v| v.is_finite()))) {
            return Err(refuse(&format!("cannot keep the {} (Ø{:.1}) off the {}: it stands in the reach of the tool", b.name, 2.0 * b.r, o.who)));
        }
    }
    Ok(())
}
