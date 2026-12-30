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
//! A lone B table turns about Y, and its letters are that angle. A control
//! that wraps the table can take a half turn or more the other way round
//! (#9868, as #9841 reads a table under a head): [`other_way_about_y`] gives
//! that way in pieces, which do not go over B 180 either.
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
/// laws (#9868). The posts refuse a pose further out by name.
const IN_PLANE: f64 = crate::verify::PLANE_TOL;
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
    /// nothing. The piece past the pole starts from the pole of its own side:
    /// part `k` of the axis, zero at the pole, takes the sign of that side.
    fn turn(&mut self, (at, mv): (usize, &Move), turn: f64, axis: &impl Fn(f64) -> [f64; 3], poles: &[f64], k: usize) {
        let on = |s: f64, side: f64| {
            let (mut v, beside) = (axis(s), axis(side)[k]);
            if v[k].abs() < AT_POLE {
                v[k] = AT_POLE.copysign(beside);
            }
            v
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
                if on(done, side)[k].abs() <= AT_POLE {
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
    walk_x(m, path, false)
}

/// The whole of `path` as machine `m` runs it (#9868): each move that
/// [`about_x`] cuts in its pieces, each other move as it is. None as for
/// [`about_x`].
pub(crate) fn turned_about_x(m: &Machine, path: &Toolpath) -> Option<Pieces> {
    walk_x(m, path, true)
}

/// [`about_x`]; `keep`: each move that it does not cut too.
fn walk_x(m: &Machine, path: &Toolpath, keep: bool) -> Option<Pieces> {
    if !path.moves.iter().any(|mv| mv.axis.is_some()) || !tilt_chain::posts_a_turn_short(m) {
        return None;
    }
    let mut out = Pieces::default();
    let mut cut = false;
    // The first move starts on its own pose (`verify::midpose`).
    let mut held = path.moves.first().and_then(|mv| mv.axis).unwrap_or(UP);
    for (i, mv) in path.moves.iter().enumerate() {
        let from = held;
        held = mv.axis.unwrap_or(from);
        let before = out.path.moves.len();
        if let (Some(a), Some(b)) = (angle_about_x(from), angle_about_x(held))
            && mv.from.is_finite()
            && mv.to.is_finite()
        {
            x_turns(&mut out, (i, mv), (from, held), (a, b));
        }
        cut |= out.path.moves.len() > before;
        if keep && out.path.moves.len() == before {
            out.push(*mv, Some(i));
        }
    }
    cut.then_some(out)
}

/// The pieces of move `i` from pose `from` to `to`, at `a` and `b` degrees
/// about X, where the way about X is not that of the letters.
fn x_turns(out: &mut Pieces, (i, mv): (usize, &Move), (from, held): ([f64; 3], [f64; 3]), (a, b): (f64, f64)) {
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
            out.turn((i, mv), turn.abs(), &axis, &poles, 2);
        }
    }
}

/// The other way round of each turn of `path` about Y of a half turn or more
/// (#9868), in pieces: the way of a lone B table that a control which wraps
/// it can take. The letters of such a pose are the angle about Y, so the
/// path itself is the way of the letters. None when no turn is that long. A
/// pose off the XZ plane gives no turn: the table cannot stand it upright,
/// and the post gate refuses it by name.
pub(crate) fn other_way_about_y(path: &Toolpath) -> Option<Pieces> {
    let about_y = |[x, y, z]: [f64; 3]| {
        let deg = x.atan2(z).to_degrees();
        (y.abs() <= IN_PLANE && deg.is_finite()).then_some(deg)
    };
    let mut out = Pieces::default();
    let mut held = path.moves.first().and_then(|mv| mv.axis).unwrap_or(UP);
    for (i, mv) in path.moves.iter().enumerate() {
        let from = held;
        held = mv.axis.unwrap_or(from);
        let (Some(a), Some(b)) = (about_y(from), about_y(held)) else { continue };
        if !(mv.from.is_finite() && mv.to.is_finite()) || (b - a).abs() < 180.0 - HALF_TURN {
            continue;
        }
        let turn = (b - a) - 360.0_f64.copysign(b - a);
        let axis = |s: f64| {
            let (sin, cos) = (a + turn * s).to_radians().sin_cos();
            [sin, 0.0, cos]
        };
        // The letters say B 180 or B -180 by the sign of a zero X.
        let mut poles = [-540.0, -180.0, 180.0, 540.0].map(|p| (p - a) / turn);
        poles.sort_by(f64::total_cmp);
        out.turn((i, mv), turn.abs(), &axis, &poles, 0);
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
