//! The entry settings of the V2 2D Pocket (#7794): the descent angle of the
//! helix that enters each level, read from the pitch or the angle that the
//! old planner reads for that level, and the pre-drilled entry, refused by
//! name. Provenance: our own design record
//! `docs/decisions/7794-v2-pocket-entries.md`; the pitch of a helix of
//! radius r at angle a is 2 pi r tan(a) (Machinery's Handbook, helical
//! interpolation).

use crate::entry::Entry3D;
use crate::links::Links;

use super::super::start_plane::lifted_from;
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

/// True when a helix pitch or a helix angle is set: the circles round an
/// island (`islands`) open from a helix of the ramp angle and read none.
pub(super) fn pitched(links: &Links) -> bool {
    let (a, d) = (&links.approach, crate::approach::Approach::DEFAULT);
    links.helix_pitch != 0.0 || a.helix_pitch != d.helix_pitch || a.helix_angle != d.helix_angle
}

/// How much a fitted pitch is raised (relative) so that the kernel's whole
/// half-turns, rounded up from the drop, come out at exactly the turns of
/// the fit and not one half-turn more: 1e-12 of the pitch, far under any
/// tolerance of the path.
const FIT: f64 = 1e-12;

/// The pitch (mm per turn) that the old planner asks for the helix of the
/// level, `prev` the level above it (`None` at the first), as
/// `descent::plan_arm` reads it: after the first level of a Helix level
/// transition, `links.helix_pitch`; else the entry's helix angle or pitch
/// (`Approach::entry_pitch`); and a pitch of 0 there is its own law of one
/// turn for each 2 r of drop (`links::helix_turns`). 0 when no pitch is set
/// at all (neither the entry's nor the transition's): the V2 law, as V2
/// planned it before #7794. Every job with a pitch set was refused before,
/// so each of them follows the old planner's law on every level.
fn asked(p: &PocketParams, prev: Option<f64>) -> f64 {
    let (links, r) = (&p.links, p.helix_radius);
    let entry = links.approach.entry_pitch(r);
    if !(entry > 0.0 || links.helix_pitch > 0.0) {
        return 0.0;
    }
    let pitch = match prev {
        Some(_) if links.transition == Some(Entry3D::Helix) => links.helix_pitch,
        _ => entry,
    };
    if pitch > 0.0 { pitch } else { 2.0 * r }
}

/// The old planner's cap of `pitch` (`links::helix_turns`): `drop` in
/// whole turns of at most `pitch`, at least one.
fn whole(drop: f64, pitch: f64) -> f64 {
    drop / (drop / pitch).ceil().max(1.0)
}

/// The old planner's capped pitch of the helix of the level at `z`, `prev`
/// the level above it (`None` at the first). Its helix of the first level
/// starts at the plunge height over the top, never over the clearance plane
/// (`descent::descent_from`). Each later one starts where the link of the
/// level leaves it (`ladder_links`): lifted to the clearance or the retract
/// plane, at the plunge height over the level above, never over that plane
/// (`start_plane::lifted_from`); on the level above itself after a
/// keep-down link, or where the lifted plan stands down to the floor plan
/// (`push_lifted`). The whole-turn cap is not monotonic in the drop (a
/// sawtooth), so the least cap of those starts is taken: never steeper than
/// the old planner's helix, whichever start it takes.
fn capped(p: &PocketParams, prev: Option<f64>, z: f64, pitch: f64) -> f64 {
    let ph = p.links.approach.plunge_height;
    let Some(prev) = prev else {
        return whole((p.top_z + ph).min(p.clearance_z) - z, pitch);
    };
    let hop = p.retract_z.unwrap_or(p.clearance_z).min(p.clearance_z);
    [prev, lifted_from(prev, p.clearance_z, ph), lifted_from(prev, hop, ph)]
        .into_iter()
        .map(|from| whole(from - z, pitch))
        .fold(f64::INFINITY, f64::min)
}

/// The descent angle (degrees) of the helix of the level at `z`, `prev` the
/// level above it (`None` at the first); each V2 helix starts `air` over the
/// top (#7786). The pitch asked (`asked`) is capped as the old planner caps
/// it on that level (`capped`), then fitted in whole turns to the V2 drop
/// from the top plus `air`: so the helix starts there exactly, under the
/// clearance plane, takes at least one whole turn, and is never steeper than
/// the old planner's helix of the level nor than the pitch asked. No pitch
/// set keeps the V2 law: the ramp angle of the links. `validate` holds each
/// pitch at 0 or more and each angle under 90 degrees.
pub(super) fn helix_angle(p: &PocketParams, prev: Option<f64>, z: f64, air: f64) -> f64 {
    let (pitch, r) = (asked(p, prev), p.helix_radius);
    if !(pitch > 0.0 && r > 0.0) {
        return p.links.ramp_angle;
    }
    // The drop is the very expression of the kernel's helix start
    // (`Heights::start`), so the fit and the kernel agree to the bit.
    let fitted = whole((p.top_z - z) + air, capped(p, prev, z, pitch)) * (1.0 + FIT);
    (fitted / (std::f64::consts::TAU * r)).atan().to_degrees()
}

#[cfg(test)]
#[path = "pocket_v2_entry_tests.rs"]
mod tests;
