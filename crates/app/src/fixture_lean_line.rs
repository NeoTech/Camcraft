//! Whether the tool of a machine with an A and a B rotary stands where the pose that is read says (#10211).
//! The laws for fixtures read the A about X and the B about Y. The solver of the post takes a stated line up to
//! about 2.6 deg from that as if it were exact. A rotary counts as not used only where that makes no difference:
//! at each angle that it goes through, its stated line and the exact one put the tool on the same axis. There
//! is no list of such angles. Zero and a whole turn follow for each line, and half a turn only for a level line
//! of a head that carries nothing but the tool. A table carries the part, and there each point has to come out right.
//!
//! Provenance: rotation about a fixed line (Rodrigues' formula; J. J. Craig, "Introduction to Robotics",
//! ch. 2), on the lines of the machine file; no vendor source consulted.

use crate::cl::Toolpath;
use crate::fixture_table_head::{along, leans, pair, poses};
use crate::machine::{AxisLimits, Machine, tilt_chain::JointTrack};
use crate::posting::index_swing::{RotaryLine, rotary_line};
use crate::swing_pieces::{SAME_WAY, UP, angle_about_x};
use crate::verify::{HeadTilt, TablePose};

type V = [f64; 3];

/// `v` turned by `deg` about the unit line `k`.
fn turned(v: V, k: V, deg: f64) -> V {
    let (s, c) = deg.to_radians().sin_cos();
    let dot = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
    let cross = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
    [0, 1, 2].map(|i| v[i] * c + cross[i] * s + k[i] * dot * (1.0 - c))
}

/// Rotary `r` is not used on the turn `from` to `to`, degrees: about its stated line it holds the tool where a
/// turn about the line `exact` holds it, all the way. Two ways that stay [`SAME_WAY`] together are one, as for
/// each other turn that these laws read. `inner` says that `r` is a head that carries the upright tool itself. An
/// outer rotary carries a tool that can stand anywhere, and a table carries the part under the tip: there each
/// direction has to come out right.
pub(crate) fn stands(r: &AxisLimits, exact: V, inner: bool, (from, to): (f64, f64)) -> bool {
    let Some(line) = r.axis else { return false };
    let long = line[0].hypot(line[1]).hypot(line[2]);
    let line = line.map(|c| c / long);
    let carried: &[V] = if inner { &[UP] } else { &[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], UP] };
    // A number that is no number is not at rest.
    (0..=32).map(|i| from + (to - from) * f64::from(i) / 32.0).all(|deg| {
        let apart = |v: &V| {
            let (is, read) = (turned(*v, line, deg), turned(*v, exact, deg));
            (0..3).map(|k| (is[k] - read[k]).powi(2)).sum::<f64>()
        };
        carried.iter().map(apart).sum::<f64>().sqrt() <= SAME_WAY.to_radians()
    })
}

/// Each pose and each turn of `path` is read where the machine has it, as far as the line of a rotary decides
/// that: one that leans out of level (#10211), and a level one that is off X or Y (#10231). The index swing law
/// refuses a line that leans for a rotary that turns the part, and nothing read the others for one rotary alone.
/// `joints` says that the post writes the joints of the solver; a post that does not writes A alone. A line along
/// -X only changes the sign of the word of A alone. The joints have no such sign: about -X or -Y the machine goes
/// the other way round from the one that is read, so there a rotary that is used stands on +X or +Y.
///
/// # Errors
/// By the name of the rotary.
pub(crate) fn poses_read(m: &Machine, path: &Toolpath, joints: bool) -> Result<(), String> {
    let Some((a, b)) = pair(m).filter(|_| leans(path)) else { return Ok(()) };
    let track = JointTrack::new(m);
    let x = if !joints && a.axis.is_some_and(|line| line[0] < 0.0) { -1.0 } else { 1.0 };
    let ways = [[x, 0.0, 0.0], [0.0, 1.0, 0.0]];
    // 1.4e-6 rad, far under [`SAME_WAY`]: no line passes here that `stands` refuses.
    let exact = |r: &AxisLimits, k: usize| matches!(rotary_line(r), RotaryLine::Horizontal(u) if u[k] * ways[k][k] >= 1.0 - 1e-12);
    if !track.has_pair() || (exact(a, 0) && exact(b, 1)) {
        return Ok(()); // no pair: the solver has no angles to compare
    }
    // The A and the B at the end of each move. None where the solver refuses a pose: each angle counts then.
    let held = if joints { poses(m, HeadTilt::B, path).ok() } else { Some(a_alone(path)) };
    // Half a turn of a head stands the tool on its head about each level line. A table takes the part with it.
    let head = |r: &AxisLimits| r.turns_part == Some(false);
    let rows = [(a, ways[0], head(a) && (!joints || !track.a_outer())), (b, ways[1], head(b) && track.a_outer())];
    for (k, (r, line, inner)) in rows.into_iter().enumerate().filter(|(k, (r, ..))| !exact(r, *k)) {
        let at = |p: &TablePose| if k == 0 { p.table } else { p.head };
        let rests = held.as_ref().is_some_and(|held| {
            // The first move starts on its own pose (`verify::midpose`).
            let mut before = held.first().map_or(0.0, at);
            held.iter().map(at).all(|to| stands(r, line, inner, (std::mem::replace(&mut before, to), to)))
        });
        if !rests {
            let off = if rotary_line(r) == RotaryLine::Leaning { "leans out of level" } else { [if joints { "is not along +X" } else { "is not along X" }, "is not along +Y"][k] };
            return Err(format!("the line of its {} rotary {off}, so the tool does not stand where the path says", r.name));
        }
    }
    Ok(())
}

/// The angles of a post that writes A alone. A pose that it cannot reach is no number.
fn a_alone(path: &Toolpath) -> Vec<TablePose> {
    let mut held = path.moves.first().and_then(|mv| mv.axis).unwrap_or(UP);
    path.moves.iter().map(|mv| {
        held = mv.axis.unwrap_or(held);
        TablePose { table: angle_about_x(held).unwrap_or(f64::NAN), head: 0.0 }
    }).collect()
}

/// [`poses_read`] for the steel that stands still, with the text of its laws.
///
/// # Errors
/// By name. The steel is then not judged, never read as clear.
pub(crate) fn standing_readable(m: &Machine, path: &Toolpath, joints: bool) -> Result<(), String> {
    poses_read(m, path, joints).map_err(|why| format!("a fixture that stands still is not judged: {why} ({})", m.model))
}

/// Rotary `r` of the pair turns about the exact X (`k` 0) or Y (1), or is not used on the turn `from` to `to`.
pub(crate) fn exact_or_unused(r: &AxisLimits, k: usize, inner: bool, turn: (f64, f64)) -> bool {
    let exact = if k == 0 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    along(r, k) || stands(r, exact, inner, turn)
}
