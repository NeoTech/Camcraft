//! Wear cutter compensation on straight-then-arc leads (#9911): the
//! short straight-extension law and span builder for closed contours
//! entered or left by an arc under `Compensation::Wear`.
//!
//! Provenance: RS-274 / ISO 6983 G41 / G42 / G40 linear engage / cancel
//! rules and published wear-offset practice (Machinery's Handbook; Smid,
//! "CNC Programming Handbook") - under wear compensation the register
//! holds only a small wear delta rather than the full cutter radius, so
//! the straight ramp block, arc lead radius, and uncompensated G40 wall
//! stand need not be a full radius long, but all three must hold at least
//! the wear register's margin (`min(0.25 mm, tool_radius)`). Clean-room
//! model; no vendor material consulted.

use crate::cl::{CompSpan, Move, MoveKind, PathBuilder};
use crate::geo2d::{Point2, Region};

use super::contour::{ContourParams, Lead, Side};
use super::contour_comp::{closest, refused_as, side_of, wear};
use super::contour_entry::say;
use super::face::GenError;

/// The shortest straight extension, lead arc radius, and uncompensated
/// G40 wall stand, mm (about 0.010 in), under wear compensation on Arc
/// leads (#9911). Every posted wear arc-lead path holds at least this
/// margin (capped by tool radius), so wear deltas strictly below it run
/// without alarm or wall contact at the uncompensated plunge / cancel.
const WEAR_LEAD_MIN: f64 = 0.25;

/// The shortest straight extension, arc lead radius, and G40 wall stand
/// under wear compensation: capped by the tool radius so micro end mills
/// never require a longer straight under wear than under control.
pub(super) fn wear_lead_min(p: &ContourParams) -> f64 {
    WEAR_LEAD_MIN.min(p.tool_diameter * 0.5)
}

/// Format a value shorter than `need` with enough decimals that the
/// printed refusal never rounds up to `need` itself (e.g. 0.2499 vs 0.25).
pub(super) fn fmt_short(v: f64, need: f64) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    if (v * 1e3).round() / 1e3 + 1e-12 < need {
        format!("{v:.3}")
    } else if (v * 1e4).round() / 1e4 + 1e-12 < need {
        format!("{v:.4}")
    } else {
        format!("{v:.6}")
    }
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

/// Validate a wear Arc lead at the parameter door (including ext == 0,
/// so the refusal names the straight extension that works under wear).
pub(super) fn check_wear_arc(p: &ContourParams, end: &str, lead: Lead, ext: f64) -> Result<(), GenError> {
    let need = wear_lead_min(p);
    if !ext.is_finite() || ext <= 0.0 {
        return Err(refused_as(
            p,
            format!(
                "needs a straight lead-{end} of at least the tool radius, or a straight lead-{end} extension of at least {need:.2} mm with an Arc lead-{end} - \
                 an arc lead-{end} alone cannot carry G41/G42"
            ),
        ));
    }
    let tol = p.tolerance.max(1e-6);
    if let Lead::Arc { radius } = lead
        && (!radius.is_finite() || radius <= tol || radius + 1e-9 < need)
    {
        return Err(refused_as(
            p,
            format!(
                "needs an arc lead-{end} radius of at least {need:.2} mm - the lead-{end} radius is {} mm",
                fmt_short(radius, need)
            ),
        ));
    }
    let where_ext = if end == "in" { "before" } else { "after" };
    if ext + 1e-9 < need {
        return Err(refused_as(
            p,
            format!(
                "needs a straight lead-{end} extension of at least {need:.2} mm {where_ext} the arc - the lead-{end} extension is {} mm",
                fmt_short(ext, need)
            ),
        ));
    }
    Ok(())
}

/// Distance, mm, the uncompensated cutter edge at `q` stands clear of
/// the cut wall (`center` is the part contour offset by `r + leave`).
/// Returns `0.0` when `q` is not strictly on the legal air side.
fn g40_stand(center: &Region, inside: bool, q: Point2) -> f64 {
    if !(q.x.is_finite() && q.y.is_finite()) || center.contains(q) != inside {
        return 0.0;
    }
    closest(center, q).map_or(0.0, |(_, _, _, d)| d)
}

fn move_len(m: &Move) -> f64 {
    (m.to.x - m.from.x).hypot(m.to.y - m.from.y)
}

fn arc_radius(m: &Move) -> Option<f64> {
    m.arc.map(|a| (m.from.x - a.center.x).hypot(m.from.y - a.center.y))
}

fn max_arc_err(moves: &[Move]) -> f64 {
    moves
        .iter()
        .filter_map(|m| {
            let a = m.arc?;
            let r0 = (m.from.x - a.center.x).hypot(m.from.y - a.center.y);
            let r1 = (m.to.x - a.center.x).hypot(m.to.y - a.center.y);
            Some((r0 - r1).abs())
        })
        .fold(0.0, f64::max)
}

/// The wear span of a ring entered or left by an arc: G41/G42 rides the
/// straight before the lead-in arc and G40 the straight after the
/// lead-out arc. `moves[lead_at..walk_at]` are the lead-in,
/// `walk_at..out_at` the ring and `out_at..` the lead-out. `center` is
/// the cut-wall cutter-centre region used to prove uncompensated G40
/// plunge/cancel wall clearance. Returns `None` when neither end is a
/// wear arc (`push_span` handles straight leads).
#[allow(clippy::too_many_arguments)]
pub(super) fn push_wear_arcs(
    b: &mut PathBuilder,
    center: &Region,
    p: &ContourParams,
    lead_at: usize,
    walk_at: usize,
    out_at: usize,
    lead_notes: &mut Vec<String>,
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
        let s_c = Point2::new(f.from.x, f.from.y);
        let min_ext = wear_lead_min(p);
        let need_in = if arc_in { min_ext } else { p.tool_diameter * 0.5 };
        let need_out = if arc_out { min_ext } else { p.tool_diameter * 0.5 };
        let mut wear_limit = f64::INFINITY;
        for (end, m, need) in [("in", m_in, need_in), ("out", m_out, need_out)] {
            let len = if m.arc.is_some() { 0.0 } else { move_len(m) };
            if m.arc.is_some() || !len.is_finite() || len + 1e-9 < need {
                return Err(refused_as(
                    p,
                    format!(
                        "needs a straight lead-{end} of at least {need:.3} mm at ({:.3}, {:.3}) - the room law left {} mm",
                        s_c.x, s_c.y, fmt_short(len, need)
                    ),
                ));
            }
            wear_limit = wear_limit.min(len);
        }
        for (end, has_arc, idx) in [("in", arc_in, first + 1), ("out", arc_out, last - 1)] {
            if !has_arc {
                continue;
            }
            let Some(m) = moves.get(idx) else {
                return Err(refused_as(p, format!("needs an arc lead-{end} beside its straight extension")));
            };
            let Some(rad) = arc_radius(m) else {
                return Err(refused_as(p, format!("needs an arc lead-{end} beside its straight extension")));
            };
            if !rad.is_finite() || rad + 1e-9 < min_ext {
                return Err(refused_as(
                    p,
                    format!(
                        "needs an arc lead-{end} radius of at least {min_ext:.3} mm at ({:.3}, {:.3}) - the room law left {} mm",
                        s_c.x, s_c.y, fmt_short(rad, min_ext)
                    ),
                ));
            }
            wear_limit = wear_limit.min(rad);
        }
        let inside = p.side == Side::Inside;
        for (what, pt) in [("plunge before G41/G42", m_in.from), ("cancel end after G40", m_out.to)] {
            let q = Point2::new(pt.x, pt.y);
            let stand = g40_stand(center, inside, q);
            if stand + 1e-9 < min_ext {
                return Err(refused_as(
                    p,
                    format!(
                        "needs at least {min_ext:.3} mm wall clearance at the uncompensated {what} ({:.3}, {:.3}) - only {} mm is clear, so a positive wear value would cut the wall",
                        q.x, q.y, fmt_short(stand, min_ext)
                    ),
                ));
            }
            wear_limit = wear_limit.min(stand);
        }
        let z = m_in.to.z;
        if moves[first..=last]
            .iter()
            .any(|m| (m.from.z - z).abs() > 1e-9 || (m.to.z - z).abs() > 1e-9 || m.kind != MoveKind::Feed)
        {
            return Err(refused_as(p, "needs one planar feed walk between its leads"));
        }
        let programmed = true_up_wear(&moves[first..=last], p.tolerance, (arc_in, arc_out), (need_in, need_out), min_ext);
        if let (Some(p0), Some(p1)) = (programmed.first(), programmed.last()) {
            wear_limit = wear_limit.min(move_len(p0)).min(move_len(p1));
        }
        if arc_in && let Some(rad) = programmed.get(1).and_then(arc_radius) {
            wear_limit = wear_limit.min(rad);
        }
        if arc_out && let Some(rad) = programmed.len().checked_sub(2).and_then(|i| programmed.get(i)).and_then(arc_radius) {
            wear_limit = wear_limit.min(rad);
        }
        say(
            lead_notes,
            format!(
                "wear compensation: arc leads hold up to {wear_limit:.3} mm of wear register (keep |D| strictly below {wear_limit:.3} mm)"
            ),
        );
        push_wear_text(b, p, first, last, s_c, programmed)
    })
}

/// Run [`super::contour_comp_true::true_up`] on a wear span's centre moves,
/// falling back to `raw` if snapping joins shortened either straight
/// engage/cancel block below `need`, shrank a lead arc below `arc_need`,
/// or regressed arc radius accuracy.
pub(super) fn true_up_wear(raw: &[Move], tol: f64, arcs: (bool, bool), need: (f64, f64), arc_need: f64) -> Vec<Move> {
    let cand = super::contour_comp_true::true_up(raw, tol, arcs);
    let straight_ok = |m: Option<&Move>, min_len: f64| m.is_some_and(|m| m.arc.is_none() && move_len(m) + 1e-9 >= min_len);
    let arc_ok = |has: bool, m: Option<&Move>| {
        !has || m.and_then(arc_radius).is_some_and(|r| r.is_finite() && r + 1e-9 >= arc_need)
    };
    let n = cand.len();
    let ends_ok = straight_ok(cand.first(), need.0)
        && straight_ok(cand.last(), need.1)
        && arc_ok(arcs.0, cand.get(1))
        && arc_ok(arcs.1, n.checked_sub(2).and_then(|i| cand.get(i)))
        && max_arc_err(&cand) <= max_arc_err(raw).max(1e-4);
    if ends_ok { cand } else { raw.to_vec() }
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

#[cfg(test)]
#[path = "contour_comp_wear_tests.rs"]
mod tests;
