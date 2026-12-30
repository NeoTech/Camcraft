//! The poses that law (d7) ([`super`], #9056) reads along one rapid. Our own bounded sampling of a straight or turning move ([`super::midpose`]); no vendor material consulted.

use super::super::midpose::{self, Pose};
use super::super::rapid_stack_lean_turn::{half_turn_about_x, half_turn_in_b, unit};
use super::super::upright::is_upright;
use super::At;

use crate::cl::Move;
use crate::geometry::Point3;

/// The longest piece of an upright rapid that is walked at one time, mm: under the
/// count cap of [`midpose`] at its own step.
const PIECE: f64 = 2000.0;
/// The most pieces. A longer rapid has a wider step, and it is read as before.
const MOST_PIECES: usize = 16;

/// `m` in pieces of [`PIECE`] mm or less where it is a straight upright rapid under one
/// pose (#10002). Each other move is one piece.
fn pieces(m: &Move, pose: (Pose, Pose), a: &[f64; 3]) -> Vec<Move> {
    let run = (m.to.x - m.from.x).hypot(m.to.y - m.from.y).hypot(m.to.z - m.from.z);
    if m.arc.is_some() || !is_upright(a) || midpose::change(pose.0, pose.1).is_some() || !run.is_finite() || run <= PIECE {
        return vec![*m];
    }
    let n = ((run / PIECE).ceil() as usize).clamp(1, MOST_PIECES);
    let at = |k: usize| {
        let t = k as f64 / n as f64;
        Point3::new(m.from.x + t * (m.to.x - m.from.x), m.from.y + t * (m.to.y - m.from.y), m.from.z + t * (m.to.z - m.from.z))
    };
    (0..n).map(|k| Move { from: if k == 0 { m.from } else { at(k) }, to: if k + 1 == n { m.to } else { at(k + 1) }, ..*m }).collect()
}

/// The tip and the axis along `m`, both ends included, and the most travel of
/// the stack's far end between two of them. `None` where a place or a pose is
/// no number.
pub(super) fn places(m: &Move, pose: (Pose, Pose), reach: f64, chord_tol: f64) -> Option<(Vec<At>, f64)> {
    let (a, b) = (unit(pose.0)?, unit(pose.1)?);
    if !reach.is_finite() {
        return None;
    }
    // From a half turn in B on, the letters do not say which way round the machine
    // goes (#8085, #9729): read the canonical way and the other way.
    let two_ways = half_turn_in_b(a, b);
    let mut out = Vec::new();
    let mut widest = 0.0f64;
    let mut push_walk = |ivs: Vec<midpose::Interval>| -> Option<()> {
        let last = *ivs.last()?;
        out.reserve(ivs.len() + 1);
        for iv in ivs {
            let run = (iv.p1.x - iv.p0.x).hypot(iv.p1.y - iv.p0.y).hypot(iv.p1.z - iv.p0.z);
            let turn = (iv.a1[0] - iv.a0[0]).hypot(iv.a1[1] - iv.a0[1]).hypot(iv.a1[2] - iv.a0[2]);
            let step = run + reach * turn;
            if !step.is_finite() {
                return None;
            }
            widest = widest.max(step);
            out.push((iv.p0, iv.a0));
        }
        out.push((last.p1, last.a1));
        Some(())
    };
    for piece in pieces(m, pose, &a) {
        push_walk(midpose::even_intervals(&piece, a, b, reach, chord_tol))?;
    }
    if two_ways {
        push_walk(midpose::even_intervals_other_way(m, a, b, reach, chord_tol))?;
    }
    // The same turn between two Y walls is about X, and B does not show it.
    if let Some((from, to)) = half_turn_about_x(a, b) {
        let round = if to >= from { to - 360.0 } else { to + 360.0 };
        for end in [to, round] {
            push_walk(midpose::even_intervals_about_x(m, (from, end), reach, chord_tol))?;
        }
    }
    Some((out, widest))
}
