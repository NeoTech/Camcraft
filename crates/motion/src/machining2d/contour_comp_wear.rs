//! Wear cutter compensation on straight-then-arc leads (#9911): the
//! short straight-extension law and span builder for closed contours
//! entered or left by an arc under `Compensation::Wear`.
//!
//! Provenance: RS-274 / ISO 6983 G41 / G42 / G40 linear engage / cancel
//! rules and published wear-offset practice (Machinery's Handbook; Smid,
//! "CNC Programming Handbook") - under wear compensation the register
//! holds only a small wear delta rather than the full cutter radius, so
//! the straight ramp block before an arc lead need not be a full radius
//! long. Clean-room model; no vendor material consulted.

use crate::cl::{CompSpan, Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;

use super::contour::{ContourParams, Lead};
use super::contour_comp::{refused_as, side_of, wear};
use super::face::GenError;

/// The shortest straight, mm, a wear register is built or withdrawn
/// over (about 0.010 in). The register holds only the wear delta, so
/// the ramp block need not be a full cutter radius long as under
/// control compensation - a full radius does not fit inside a bore
/// little wider than its cutter.
const WEAR_LEAD_MIN: f64 = 0.25;

/// The shortest straight extension before or after an Arc lead under
/// wear compensation: capped by the tool radius so micro end mills
/// never require a longer straight under wear than under control.
pub(super) fn wear_lead_min(p: &ContourParams) -> f64 {
    WEAR_LEAD_MIN.min(p.tool_diameter * 0.5)
}

/// Does this end ride the straight-then-arc shape under wear: an Arc
/// lead with a straight extension, G41/G42 on the extension and the arc
/// tangent onto the wall?
pub(super) fn wear_arc(p: &ContourParams, lead: Lead, ext: f64) -> bool {
    wear(p) && matches!(lead, Lead::Arc { .. }) && ext > 0.0
}

/// [`wear_arc`] of the lead-in and of the lead-out.
pub(super) fn wear_arcs(p: &ContourParams) -> (bool, bool) {
    let a = &p.links.approach;
    (wear_arc(p, p.lead, a.ext_in), wear_arc(p, p.lead_out_shape(), a.ext_out))
}

/// Validate a wear straight-then-arc lead at the parameter door.
pub(super) fn check_wear_arc(p: &ContourParams, end: &str, lead: Lead, ext: f64) -> Result<(), GenError> {
    let tol = p.tolerance.max(1e-6);
    if let Lead::Arc { radius } = lead
        && (!radius.is_finite() || radius <= tol)
    {
        return Err(refused_as(p, format!("needs a positive arc lead-{end} radius")));
    }
    let need = wear_lead_min(p);
    if !ext.is_finite() || ext + 1e-9 < need {
        return Err(refused_as(
            p,
            format!(
                "needs a straight lead-{end} extension of at least {need:.2} mm before the arc - the lead-{end} extension is {ext:.3} mm"
            ),
        ));
    }
    Ok(())
}

/// The wear span of a ring entered or left by an arc: G41/G42 rides the
/// straight before the lead-in arc and G40 the straight after the
/// lead-out arc. `moves[lead_at..walk_at]` are the lead-in,
/// `walk_at..out_at` the ring and `out_at..` the lead-out. Returns
/// `None` when neither end is a wear arc (`push_span` handles straight
/// leads).
pub(super) fn push_wear_arcs(
    b: &mut PathBuilder,
    p: &ContourParams,
    lead_at: usize,
    walk_at: usize,
    out_at: usize,
) -> Option<Result<(), GenError>> {
    let (arc_in, arc_out) = wear_arcs(p);
    (arc_in || arc_out).then(|| {
        let len_all = b.moves_len();
        if arc_in && walk_at < lead_at + 2 {
            return Err(refused_as(p, "needs a straight lead-in extension before the arc - the room law left none"));
        }
        if !arc_in && walk_at <= lead_at {
            return Err(refused_as(p, "found no lead-in move to engage on"));
        }
        if arc_out && len_all < out_at + 2 {
            return Err(refused_as(p, "needs a straight lead-out extension after the arc - the room law left none"));
        }
        if !arc_out && len_all <= out_at {
            return Err(refused_as(p, "found no lead-out move to cancel on"));
        }
        let first = if arc_in { lead_at } else { walk_at - 1 };
        let last = if arc_out { len_all - 1 } else { out_at };
        let moves = b.moves();
        let (Some(m_in), Some(m_out), Some(f)) = (moves.get(first), moves.get(last), moves.get(walk_at)) else {
            return Err(refused_as(p, "found no lead-in or lead-out move to engage on"));
        };
        if first >= last {
            return Err(refused_as(p, "found no cutting walk between the wear leads"));
        }
        if arc_in && moves.get(first + 1).is_none_or(|m| m.arc.is_none()) {
            return Err(refused_as(p, "needs an arc lead-in after its straight extension"));
        }
        if arc_out && moves.get(last - 1).is_none_or(|m| m.arc.is_none()) {
            return Err(refused_as(p, "needs an arc lead-out before its straight extension"));
        }
        let s_c = Point2::new(f.from.x, f.from.y);
        let min_ext = wear_lead_min(p);
        let need_in = if arc_in { min_ext } else { p.tool_diameter * 0.5 };
        let need_out = if arc_out { min_ext } else { p.tool_diameter * 0.5 };
        for (end, m, need) in [("in", m_in, need_in), ("out", m_out, need_out)] {
            let len = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            if m.arc.is_some() || len + 1e-9 < need {
                return Err(refused_as(
                    p,
                    format!(
                        "needs a straight lead-{end} of at least {need:.3} mm at ({:.3}, {:.3}) - the room law left {:.3} mm",
                        s_c.x,
                        s_c.y,
                        if m.arc.is_some() { 0.0 } else { len }
                    ),
                ));
            }
        }
        let z = m_in.to.z;
        if moves[first..=last]
            .iter()
            .any(|m| (m.from.z - z).abs() > 1e-9 || (m.to.z - z).abs() > 1e-9 || m.kind != MoveKind::Feed)
        {
            return Err(refused_as(p, "needs one planar feed walk between its leads"));
        }
        let programmed = true_up_wear(&moves[first..=last], p.tolerance, (arc_in, arc_out), (need_in, need_out));
        push_wear_text(b, p, first, last, s_c, programmed)
    })
}

/// Run [`super::contour_comp_true::true_up`] on a wear span's centre moves,
/// falling back to `raw` if snapping joins shortened either straight
/// engage/cancel block below its required minimum `(need_in, need_out)`.
pub(super) fn true_up_wear(raw: &[Move], tol: f64, arcs: (bool, bool), need: (f64, f64)) -> Vec<Move> {
    let cand = super::contour_comp_true::true_up(raw, tol, arcs);
    let ok = |m: Option<&Move>, min_len: f64| {
        m.is_some_and(|m| m.arc.is_none() && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) + 1e-9 >= min_len)
    };
    if ok(cand.first(), need.0) && ok(cand.last(), need.1) { cand } else { raw.to_vec() }
}

/// Push a wear-compensated span over `first..=last` with the given
/// programmed text (centre moves, with joins trued when applicable).
pub(super) fn push_wear_text(
    b: &mut PathBuilder,
    p: &ContourParams,
    first: usize,
    last: usize,
    s_c: Point2,
    programmed: Vec<Move>,
) -> Result<(), GenError> {
    let span = CompSpan { side: side_of(p), radius: p.tool_diameter * 0.5, wear: true, first, last, programmed };
    if !span.is_sane(b.moves()) {
        return Err(refused_as(p, format!("could not chain its centre walk at ({:.3}, {:.3})", s_c.x, s_c.y)));
    }
    b.push_comp(span);
    Ok(())
}
