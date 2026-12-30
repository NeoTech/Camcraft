//! Law (d7) ([`super::rapid_stack_lean`]): the turns of the tool axis that a machine can make either way round (#8085, #9729), for a rapid that the law reads and for a cut before it (#9769). Provenance: plane geometry of the rotary letters (RS-274 states an end angle, not a way round); our own reading, no vendor material consulted.

use super::midpose::{self, Pose};

use crate::cl::{axis_to_angles, normalize_axis, MoveKind, Toolpath};

/// The least turn in B, or about X, that a machine can make either way round, degrees: 180
/// less the step of an angle in a program. The posts write three decimals, so each of the
/// two letters is up to 0.0005 off. The walls of an STL (32-bit numbers) are some 1e-6
/// degrees off the vertical, and the program then has the same half turn.
const HALF_TURN: f64 = 180.0 - 1e-3;

/// The unit axis of a pose, `None` for one that is no direction.
pub(super) fn unit(a: Pose) -> Option<[f64; 3]> {
    a.map_or(Some([0.0, 0.0, 1.0]), normalize_axis)
}

/// Whether the turn from `a` to `b` is a half turn in B or more.
pub(super) fn half_turn_in_b(a: [f64; 3], b: [f64; 3]) -> bool {
    (axis_to_angles(b)[1] - axis_to_angles(a)[1]).abs() >= HALF_TURN
}

/// The angles about X of a turn between two poses in the YZ plane that is a half turn
/// or more: B does not show it.
pub(super) fn half_turn_about_x(a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
    midpose::turn_about_x(a, b).filter(|(from, to)| (to - from).abs() >= HALF_TURN)
}

/// Whether a machine can turn from `a` to `b` either way round.
pub(super) fn two_ways(a: [f64; 3], b: [f64; 3]) -> bool {
    half_turn_in_b(a, b) || half_turn_about_x(a, b).is_some()
}

/// Whether move `at` is a rapid that turns the tool axis by a half turn or more, so that a
/// machine can go either way round and this law reads the two ways (#9729). The words of a
/// finding on it name the turn and the way out.
#[must_use]
pub fn turns_two_ways(path: &Toolpath, at: usize) -> bool {
    let Some(m) = path.moves.get(at).filter(|m| m.kind == MoveKind::Rapid) else { return false };
    // The modal pose, as `midpose::poses` reads it: the first move starts on its own.
    let held = path.moves.iter().take(at).rev().find_map(|m| m.axis).or(if at == 0 { m.axis } else { None });
    let (Some(a), Some(b)) = (unit(held), unit(m.axis.or(held))) else { return false };
    two_ways(a, b)
}
