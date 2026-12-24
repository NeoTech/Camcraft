//! The entry settings of the V2 2D Pocket (#7794): the descent angle of the
//! helix that enters each level, read from the pitch or the angle that the
//! old planner reads for that level, and the pre-drilled entry, refused by
//! name. Provenance: our own design record
//! `docs/decisions/7794-v2-pocket-entries.md`; the pitch of a helix of
//! radius r at angle a is 2 pi r tan(a) (Machinery's Handbook, helical
//! interpolation).

use crate::entry::Entry3D;
use crate::links::Links;

use super::PocketParams;

/// The refusal of a pre-drilled entry (#3750 puts it first in the entry
/// order): the pocket recipe opens its rings from a helix centred on its
/// seed, and has no entry into a hole.
pub(super) const PREDRILLED: &str = "does not plan a pre-drilled entry yet: its rings open from a helix; turn Pre-drilled entry off";

/// `links` with the two helix settings of the approach at their defaults:
/// they are planned here, and `supported_approach` reads the rest. A
/// pre-drilled entry is refused by name first.
pub(super) fn cleared(links: &Links) -> Result<Links, &'static str> {
    if links.approach.predrilled {
        return Err(PREDRILLED);
    }
    let mut out = *links;
    let d = crate::approach::Approach::DEFAULT;
    (out.approach.helix_pitch, out.approach.helix_angle) = (d.helix_pitch, d.helix_angle);
    Ok(out)
}

/// The descent angle (degrees) of the helix of a level, as the old planner
/// reads its pitch (`descent::plan_arm`): a level after the first of a Helix
/// level transition descends by `links.helix_pitch`; each other level by the
/// entry's own helix angle or pitch (`Approach::entry_pitch`). A pitch of 0
/// there keeps the V2 law: the ramp angle of the links. `validate` holds
/// each pitch at 0 or more and each angle under 90 degrees.
pub(super) fn helix_angle(p: &PocketParams, first: bool) -> f64 {
    let (links, a) = (&p.links, &p.links.approach);
    let transition = !first && links.transition == Some(Entry3D::Helix) && links.helix_pitch > 0.0;
    let pitch = if transition {
        links.helix_pitch
    } else if a.helix_angle > 0.0 {
        return a.helix_angle;
    } else {
        a.helix_pitch
    };
    if pitch > 0.0 && p.helix_radius > 0.0 {
        (pitch / (std::f64::consts::TAU * p.helix_radius)).atan().to_degrees()
    } else {
        links.ramp_angle
    }
}

#[cfg(test)]
#[path = "pocket_v2_entry_tests.rs"]
mod tests;
