//! Rotary Flow with a flat end mill or a bull nose (#7523, slice 2).
//!
//! The kind plans its flow passes as BALL CENTRES (the band's flow
//! lines, pushed out until the ball clears the mesh and proved by the
//! swept-ball guard, [`super::rotary_flow`]) and stands the tool on the
//! pose its own law gives each centre: the radial, or the normal of a
//! flat face of the part (#7380) and the blends beside it. Each pose is
//! square to the rotary axis. A flat or bull-nose cutter on that pose
//! does not touch where the ball touches: in a groove its rim rests on
//! the walls, on a taper on the high side, so the ball's tip would put
//! the face into the part. So every point the ball program states is
//! SEATED for the real cutter by Rotary Parallel's seat
//! ([`super::rotary_parallel_shaped`]): it stays on the line through its
//! ball centre along that pose and moves out along it until no part of
//! the cutter is inside the mesh; nothing moves in. Each move between
//! seated points is proved never to carry the cutter deeper than the
//! seat's depth into the part, split, cut as a step, or refused by name;
//! a rapid is proved wholly clear or refused.
//!
//! Over a flat the ball crosses in ONE chord under one held pose (Route
//! A of #7169). The seat reads such a chord in short pieces; where they
//! stand in one line under one pose they are joined again into one
//! chord, which is proved whole before it replaces them.
//!
//! The spiral link styles (#8246) are seated the same way: the ball's
//! ramps and its one continuous curve are points and chords like any
//! pass, each seated and each move proved. The radial stepdown seats
//! each of the ball's levels ([`super::rotary_flow_shaped_ladder`]).
//!
//! What is not proved for a flat or bull-nose tool is refused by name
//! before any planning: a stock to leave, "Do not touch" items, a pass
//! lead, a lead or lag angle and a lateral shift.
//!
//! A turn whose pose passes the pole of the controller's letters is cut
//! there ([`super::rotary_flow_letters`]): the letters would otherwise
//! swing the axis off the circle the seat proved.
//!
//! Provenance: drop-cutter seating along the tool axis from public CAM
//! literature; our own composition on this codebase's flow passes. No
//! vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::{Tool, ToolKind};

use super::axis::Axis;
use super::rotary_flow::RotaryFlowParams;
use super::rotary_flow_frame::tool_axis;
use super::rotary_lead::RotaryLead;
use super::rotary_parallel_shaped::{proof_depth, PoseLaw, Seat};
use super::rotary_parallel_shaped_refuse::{no_as, ShapedOptions};
use super::rotary_shaped_drop::{ShapedCutter, ShapedDrop};
use super::rotary_shaped_geom::{dist, p3, part_rho};
use super::tilt::AxisControl;

pub(super) const KIND: &str = "Rotary Flow";
/// The refusal of Max passes on the one-level program: it caps the
/// levels of a stepdown, and there is none.
pub(super) const CAP_ALONE: &str = "Max passes caps a stepdown's levels, and no stepdown is set - set a stepdown, or clear Max passes";
/// Two pieces of a chord whose joint stands this far off the line of
/// their ends, mm, or less, are one chord.
const IN_LINE: f64 = 1e-9;

/// [`super::rotary_flow`] cut with the flat or bull-nose `cut` (the
/// params' tool is its stand-in: the ball of its diameter plans the
/// passes): the ball program, every point seated for the real cutter.
/// The options this slice does not prove are refused by name first;
/// `o.wrap` has no meaning for this kind and is not read.
pub fn rotary_flow_shaped(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    (cut, o): (&ShapedCutter, ShapedOptions),
) -> Result<Toolpath, GenError> {
    let ball = ball_of(cut, p)?;
    refuse(cut, p, c, &o)?;
    let q = RotaryFlowParams { tool: &ball, ..*p };
    // The poses the kernel stands each centre under (the flat-face law
    // where it holds, the radial elsewhere): `Seat::end` refuses a cut
    // whose stated pose is not this law's.
    let basis = super::rotary_flow_flat::planned_basis(facets, ax, &q, cut.radius, c, true)?;
    let lift = rim_lift(cut, basis.flats.is_some());
    let q = raised(&q, lift);
    let planned = super::rotary_flow(chains, facets, ax, &q, c)?;
    let law = |w: Point3| tool_axis(ax, &basis, w);
    let mut out = seated(&planned, facets, ax, p, cut, Some(&law))?;
    // A turn past the letters' pole is cut there, so the controller walks
    // the circle the seat proved (`rotary_flow_letters`).
    out.moves = super::rotary_flow_letters::walk_letters(KIND, out.moves)?;
    out.notes.extend(lift_note(lift));
    out.notes.push(cut_note(cut));
    Ok(out)
}

/// How much higher the cylinders the cutter links on stand for `cut`
/// where flat faces pose it (`flats`). Off the radial, the rim of its
/// bottom comes nearer the axis than a ball on the same cylinder: by
/// (sqrt 2 - 1)(radius - corner) at most, for any pose square to the
/// axis. Raised by that, its bottom never stands nearer than the ball's.
pub(super) fn rim_lift(cut: &ShapedCutter, flats: bool) -> f64 {
    if !flats {
        return 0.0;
    }
    (std::f64::consts::SQRT_2 - 1.0) * (cut.radius - cut.corner).max(0.0)
}

/// `p` with its clearance and retract cylinders `lift` higher.
pub(super) fn raised<'a>(p: &RotaryFlowParams<'a>, lift: f64) -> RotaryFlowParams<'a> {
    RotaryFlowParams { clearance: p.clearance + lift, retract: p.retract.map(|r| r + lift), ..*p }
}

/// Says that the cylinders stand higher, when they do.
pub(super) fn lift_note(lift: f64) -> Option<String> {
    (lift > 0.0).then(|| {
        format!(
            "{KIND}: over a flat face the rim of the cutter's bottom reaches nearer the axis than a ball, \
             so the cylinder it links on stands {lift:.3} mm higher"
        )
    })
}

/// The ball of `cut`'s diameter that plans the passes (its spacing law,
/// push-out and guard); the rest of the tool is the cutter's.
pub(super) fn ball_of(cut: &ShapedCutter, p: &RotaryFlowParams<'_>) -> Result<Tool, GenError> {
    if (cut.radius - p.tool.diameter * 0.5).abs() > 1e-9 {
        return Err(GenError::Invalid(format!("{KIND}: the cutter radius {} is not the planned tool's", cut.radius)));
    }
    let mut ball = p.tool.clone();
    (ball.kind, ball.corner_r) = (ToolKind::BallNose, cut.radius);
    Ok(ball)
}

/// The note every seated program carries: the cutter, and the rest that
/// holds the post.
pub(super) fn cut_note(cut: &ShapedCutter) -> String {
    format!(
        "{KIND}: cut with {} (diameter {:.3}, corner {:.3}) - each point of the ball's flow passes is moved out along its \
         pose until the real cutter rests on the part; the rest it leaves is not measured yet, so the program cannot be posted",
        cut.name(),
        2.0 * cut.radius,
        cut.corner
    )
}

/// Runs `f` with the seat of `cut` over `facets` under the pose `law`
/// (`None`: the radial), its chord budget the kind's.
pub(super) fn with_seat<T>(
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    cut: &ShapedCutter,
    law: Option<PoseLaw<'_>>,
    f: impl FnOnce(&Seat<'_>) -> Result<T, GenError>,
) -> Result<T, GenError> {
    let budget = crate::machining2d::ARC_FIT_TOL.min(p.tolerance);
    if !(budget.is_finite() && budget > 0.0) {
        return Err(GenError::Invalid(format!("{KIND}: the chord budget {budget} is not a positive length")));
    }
    let drop = ShapedDrop::new(facets, ax, cut)?;
    let seat = Seat { drop: &drop, ax, r: cut.radius, budget, cut, rho: part_rho(facets, ax), depth: proof_depth(cut, p.tolerance, budget), kind: KIND, law };
    f(&seat)
}

/// The ball program `planned` seated for `cut` against `facets`, every
/// point under `law`, the pieces of a held chord joined again.
pub(super) fn seated(planned: &Toolpath, facets: &[Triangle], ax: &Axis, p: &RotaryFlowParams<'_>, cut: &ShapedCutter, law: Option<PoseLaw<'_>>) -> Result<Toolpath, GenError> {
    with_seat(facets, ax, p, cut, law, |seat| {
        let mut out = seat.path(planned)?;
        out.moves = join_held(seat, out.moves)?;
        Ok(out)
    })
}

/// The options this slice refuses for a flat or bull-nose cutter, each
/// by name.
pub(super) fn refuse(cut: &ShapedCutter, p: &RotaryFlowParams<'_>, c: &AxisControl, o: &ShapedOptions) -> Result<(), GenError> {
    let no = |what: &str, fix: &str| Err(no_as(KIND, cut, what, fix));
    if o.leave != 0.0 {
        return no("a stock to leave (it plans a ball grown by the allowance)", "set it to 0 or use a ball-nose tool");
    }
    if o.avoid {
        return no("\"Do not touch\" items (their keep-out is built around a ball)", "clear them on this operation or use a ball-nose tool");
    }
    if o.stepdown {
        // #8246: a stepdown takes the ladder entry, so what reaches this
        // one is a cap with no levels to cap.
        return Err(GenError::Invalid(format!("{KIND} with {}: {CAP_ALONE}", cut.name())));
    }
    if o.pass_lead || p.pass_lead != RotaryLead::None {
        return no("a pass lead (its moves are planned and proved for a ball)", "set the pass lead to none");
    }
    if c.lead_deg != 0.0 || c.lag_deg != 0.0 {
        return no("a lead or lag angle (a leaning flat tool stands on its rim)", "set lead and lag to 0");
    }
    if p.lateral_shift != 0.0 {
        return no("a lateral shift (it stands the cutter beside the part's axis)", "set the lateral shift to 0");
    }
    Ok(())
}

/// The pose a move ends under.
fn pose(m: &Move) -> Option<Point3> {
    m.axis.map(p3)
}

/// Joins each run of seated feeds that stand in one line under one held
/// pose (the pose before the run, and every move's in it, the same) into
/// one chord, proved whole by the seat's own move proof. A run whose
/// joined chord is not proved keeps its pieces.
fn join_held(seat: &Seat<'_>, moves: Vec<Move>) -> Result<Vec<Move>, GenError> {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    for (i, m) in moves.into_iter().enumerate() {
        crate::cancel::check_every(i, 4095)?;
        let held = out.len().checked_sub(2).and_then(|k| pose(&out[k]));
        if let (Some(last), Some(a), Some(before)) = (out.last(), pose(&m), held)
            && m.kind == MoveKind::Feed
            && last.kind == MoveKind::Feed
            && m.arc.is_none()
            && last.arc.is_none()
            && last.feed == m.feed
            && pose(last) == Some(a)
            && before == a
            && in_line(last.from, last.to, m.to)
            && seat.march((last.from, a), (m.to, a), 0.0)?
        {
            let k = out.len() - 1;
            out[k].to = m.to;
            continue;
        }
        out.push(m);
    }
    Ok(out)
}

/// Does `b` stand on the segment `a..c`, within [`IN_LINE`], and short of
/// both ends?
fn in_line(a: Point3, b: Point3, c: Point3) -> bool {
    let (ab, ac) = (b - a, c - a);
    let l = ac.dot(ac);
    if l <= 0.0 || !l.is_finite() {
        return false;
    }
    let u = ab.dot(ac) / l;
    let off = Point3::new(ab.x - ac.x * u, ab.y - ac.y * u, ab.z - ac.z * u);
    u > 0.0 && u < 1.0 && off.dot(off).sqrt() <= IN_LINE && dist(a, b) > 0.0
}

#[cfg(test)]
#[path = "rotary_flow_shaped_tests.rs"]
mod tests;
