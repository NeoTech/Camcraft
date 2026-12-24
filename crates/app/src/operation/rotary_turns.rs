//! Which rotary words the rotary verify reads on a mounted machine
//! (#7667): the ones that the posts write for it, so a finding is about
//! the motion of the posted program.
//!
//! - One A rotary about X: the posts that turn A inside a cut (Tormach,
//!   Haas, LinuxCNC) write one angle about X and count on the short way;
//!   the others refuse a letter B that the machine has not.
//! - An A-and-B pair with A outer: the G43.4 posts write the joints that
//!   the shared chain solver gives.
//! - Any other machine keeps the pose letters: a pair with B outer
//!   posts them as they are and its control turns B, and where the chain
//!   is not known nothing is assumed (no finding is taken away).
//!
//! Provenance: our own posts and `cl::tilt_chain`; no vendor material.

use crate::machine::tilt_chain::{TiltNest, of_machine};
use crate::machine::{Machine, only_x_rotary};
use crate::verify::RotaryTurns;

/// The turns of `machine`; the letters when none is mounted.
pub(super) fn of(machine: Option<&Machine>) -> RotaryTurns {
    let Some(m) = machine else { return RotaryTurns::Letters };
    if only_x_rotary(m).is_some_and(|a| a.name.eq_ignore_ascii_case("A")) {
        return RotaryTurns::LoneA;
    }
    let chain = of_machine(m);
    match chain.nest() {
        Some(TiltNest::AOuter) => RotaryTurns::AOuter(Box::new(chain)),
        _ => RotaryTurns::Letters,
    }
}

#[cfg(test)]
#[path = "rotary_turns_tests.rs"]
mod tests;
