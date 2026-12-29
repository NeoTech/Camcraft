//! A turn of the tool axis as the machine makes it, in short pieces (#9863).
//! A path states a pose as an axis, and the laws turn the A and B letters of
//! that axis. A machine whose only rotary is an A about X has no B: its posts
//! write one angle about X, and A takes the short way to it. At A 90 each B is
//! the same pose, and past A 90 the letters say B 180, so the letters go
//! through poses that this machine cannot reach. This module gives such a turn
//! in pieces along the angle about X. No piece goes over a pole, and one that
//! starts or ends at a pole has the letters of its own side there. So in each
//! piece the letters and the angle hold the same axis, and a law that reads a
//! path reads the real way.
//!
//! Provenance: RS-274 rotary words; our own LinuxCNC and PathPilot posts
//! (`toolAngle`); no vendor source consulted.

use crate::cl::{Move, MoveKind, Toolpath, angles_to_axis, axis_to_angles};
use crate::geometry::Point3;
use crate::machine::{Machine, tilt_chain};

/// Two ways that stay this close together are one way, degrees: the step of
/// an angle in a program.
const SAME_WAY: f64 = 1e-3;
/// The most that a joint turns in one piece, degrees.
const PIECE: f64 = 1.0;
/// The chord error of an arc, mm: that of the solid law.
const ARC_SAG: f64 = 0.002;
/// The X part of an axis in the YZ plane is under this: the limit of the turn
/// laws. The posts refuse a pose further out by name.
const IN_PLANE: f64 = 1e-6;
/// A turn this close to 180 degrees can post on either side.
const HALF_TURN: f64 = 1e-3;
/// The Z part of an axis at a pole: its sign says on which side the letters are.
const AT_POLE: f64 = 1e-12;
const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// Some moves of a path, cut in pieces, each with the move that it is from.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pieces {
    pub path: Toolpath,
    /// None for the pose that a turn starts from. It is no motion.
    source: Vec<Option<usize>>,
}

impl Pieces {
    /// The move of the whole path that piece `at` is from.
    pub fn source(&self, at: usize) -> Option<usize> {
        self.source.get(at).copied().flatten()
    }

    fn push(&mut self, mv: Move, source: Option<usize>) {
        self.path.moves.push(mv);
        self.source.push(source);
    }

    /// Move `at` of the path, which turns `turn` degrees at most in a joint,
    /// with the tool on `axis` at each share of the move. No piece goes over a
    /// pole (at the shares `poles`): the letters change B there, and in between
    /// they leave the plane, where the law about the line of the table reads
    /// nothing. The piece past the pole starts from the pole of its own side.
    fn turn(&mut self, (at, mv): (usize, &Move), turn: f64, axis: &impl Fn(f64) -> [f64; 3], poles: &[f64]) {
        let on = |s: f64, side: f64| {
            let ([x, y, z], [_, _, beside]) = (axis(s), axis(side));
            if z.abs() < AT_POLE { [x, y, AT_POLE.copysign(beside)] } else { [x, y, z] }
        };
        let start = |p: Point3, axis| Move { axis: Some(axis), ..Move::new(MoveKind::Rapid, p, p, None) };
        let mut done = 0.0;
        self.push(start(mv.from, on(0.0, 0.0)), None);
        for (a, b, end) in cut(mv, turn) {
            let mut from = a;
            let first = done;
            for s in poles.iter().copied().filter(|s| *s > first && *s < end).chain([end]) {
                let t = (s - first) / (end - first);
                let to = if s == end { b } else { Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t) };
                let side = 0.5 * (done + s);
                if on(done, side)[2].abs() <= AT_POLE {
                    self.push(start(from, on(done, side)), None);
                }
                self.push(Move { from, to, arc: None, axis: Some(on(s, side)), ..*mv }, Some(at));
                (from, done) = (to, s);
            }
        }
    }
}

/// The turns of `path` that machine `m` makes about X on a different way than
/// the letters of the path do. None when there is none, and for a machine
/// with a different set of rotaries. A pose off the YZ plane gives no turn:
/// the machine cannot reach it, and the post refuses it by name.
pub(crate) fn about_x(m: &Machine, path: &Toolpath) -> Option<Pieces> {
    if !path.moves.iter().any(|mv| mv.axis.is_some()) || !tilt_chain::posts_a_turn_short(m) {
        return None;
    }
    let mut out = Pieces::default();
    // The first move starts on its own pose (`verify::midpose`).
    let mut held = path.moves.first().and_then(|mv| mv.axis).unwrap_or(UP);
    for (i, mv) in path.moves.iter().enumerate() {
        let from = held;
        held = mv.axis.unwrap_or(from);
        let (Some(a), Some(b)) = (angle_about_x(from), angle_about_x(held)) else { continue };
        if !(mv.from.is_finite() && mv.to.is_finite()) {
            continue;
        }
        let whole = (b - a) - 360.0 * ((b - a) / 360.0).round();
        // At a half turn the post takes one side by the last digit: read both.
        let other = (whole.abs() > 180.0 - HALF_TURN).then(|| whole - 360.0_f64.copysign(whole));
        for turn in std::iter::once(whole).chain(other) {
            let axis = |s: f64| {
                let (sin, cos) = (a + turn * s).to_radians().sin_cos();
                [0.0, -sin, cos]
            };
            if differs(&axis, from, held) {
                let mut poles = [-270.0, -90.0, 90.0, 270.0].map(|p| (p - a) / turn);
                poles.sort_by(f64::total_cmp);
                out.turn((i, mv), turn.abs(), &axis, &poles);
            }
        }
    }
    (!out.path.moves.is_empty()).then_some(out)
}

/// The angle about X of a tool axis, degrees from the upright. None off the YZ
/// plane.
fn angle_about_x(axis: [f64; 3]) -> Option<f64> {
    let [x, y, z] = axis;
    let deg = (-y).atan2(z).to_degrees();
    (x.abs() <= IN_PLANE && deg.is_finite()).then_some(deg)
}

/// Whether the way `axis` leaves the way of the letters from `a` to `b`.
fn differs(axis: &impl Fn(f64) -> [f64; 3], a: [f64; 3], b: [f64; 3]) -> bool {
    let (la, lb) = (axis_to_angles(a), axis_to_angles(b));
    (1..32).map(|k| f64::from(k) / 32.0).any(|s| {
        let letters = angles_to_axis([0, 1, 2].map(|k| la[k] + (lb[k] - la[k]) * s)).unwrap_or(UP);
        let on = axis(s);
        let apart = (0..3).map(|k| (letters[k] - on[k]).powi(2)).sum::<f64>().sqrt();
        // A way that is no number is not the same, and one off the plane is no way of this machine.
        !apart.is_finite() || apart > SAME_WAY.to_radians() || letters[0].abs() > IN_PLANE
    })
}

/// `mv` in pieces: no joint turns more than [`PIECE`] in one, where the joints
/// turn `turn` degrees over the move. Each has its ends and the share of the
/// move that is done at its end.
fn cut(mv: &Move, turn: f64) -> Vec<(Point3, Point3, f64)> {
    let chords = mv.segments3(ARC_SAG);
    let long = |(a, b): &(Point3, Point3)| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt();
    let total: f64 = chords.iter().map(long).sum();
    let mut out = Vec::new();
    let mut done = 0.0;
    for (at, chord) in chords.iter().enumerate() {
        let (a, b) = chord;
        // A turn on the spot has no length: each chord takes an equal share.
        let share = if total > 0.0 { long(chord) / total } else { 1.0 / chords.len() as f64 };
        let n = ((turn * share / PIECE).ceil() as usize).max(1);
        let point = |j: usize| {
            let s = j as f64 / n as f64;
            if j == n { *b } else { Point3::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s) }
        };
        for j in 0..n {
            let last = at + 1 == chords.len() && j + 1 == n;
            out.push((point(j), point(j + 1), if last { 1.0 } else { done + share * (j + 1) as f64 / n as f64 }));
        }
        done += share;
    }
    out
}

#[cfg(test)]
#[path = "swing_pieces_tests.rs"]
mod tests;
