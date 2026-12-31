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
use super::contour_comp::{refused_as, side_of, wear};
use super::contour_comp_wear_clear::{PassSlice, check_closed_uncomp_moves};
use super::contour_comp_wear_gap::{WallBound, closed_seam_inward_turn, wear_path_gap_limit};
use super::contour_entry::say;
use super::face::GenError;

/// The shortest straight extension, lead arc radius, and uncompensated
/// G40 wall stand, mm (about 0.010 in), under wear compensation on Arc
/// leads (#9911). Every posted wear arc-lead path holds at least this
/// margin (capped by tool radius), so wear deltas strictly below it run
/// without alarm or wall contact at the uncompensated plunge / cancel.
const WEAR_LEAD_MIN: f64 = 0.25;

/// Margin reserved for 4-decimal inch G-code word rounding (1 ULP = 0.00254 mm)
/// so a stated wear-register limit never exceeds the posted inch geometry (#9911).
pub(super) const POST_ROUND_MARGIN: f64 = 0.0026;

/// Tolerance for post-CL-lattice arc radius comparisons: `Move::with_arc` snaps
/// arc centres to the 1 um (`1e-6 mm`) lattice, which can shift `dist(from, center)`
/// by up to `0.71 um` on a rotated `0.250 mm` lead arc (#9911).
pub(super) const LATTICE_EPS: f64 = 2e-6;

/// Prefix shared by the single operation-wide wear-register limit note (#9911).
const WEAR_NOTE_PREFIX: &str = "wear compensation: leads, stands, wall gaps, and arcs hold up to ";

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

pub(super) fn move_len(m: &Move) -> f64 {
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

/// Round `v` down to 3 decimal places (0.001 mm) so a stated wear
/// register limit never rounds above the true geometric clearance (#9911).
pub(super) fn floor_mm3(v: f64) -> f64 {
    if !v.is_finite() || v <= 0.0 { 0.0 } else { (v * 1e3 + 1e-9).floor() / 1e3 }
}

/// Record one wear-register limit into the tightest operation-wide bound.
pub(super) fn tighten_wear_limit(slot: &mut Option<f64>, limit: f64) {
    if limit.is_finite() {
        *slot = Some(slot.map_or(limit, |prev| prev.min(limit)));
    }
}

fn format_wear_note(lim: f64) -> String {
    format!(
        "{WEAR_NOTE_PREFIX}{lim:.3} mm of wear register (keep |D| strictly below {lim:.3} mm; check clearance to fixtures or unselected geometry)"
    )
}

/// Extract the current stated wear-register limit from `notes`, if any (#9911).
pub(super) fn parse_wear_limit_note(notes: &[String]) -> Option<f64> {
    notes.iter().find_map(|n| {
        let rest = n.strip_prefix(WEAR_NOTE_PREFIX)?;
        let v: f64 = rest.split(" mm").next()?.parse().ok()?;
        v.is_finite().then_some(v)
    })
}

/// Format the single operation-wide wear-register limit note, reserving
/// [`POST_ROUND_MARGIN`] for 4-decimal inch output and rounding down.
pub(super) fn wear_limit_note(limit: Option<f64>) -> Option<String> {
    let raw = limit?;
    let lim = floor_mm3((raw - POST_ROUND_MARGIN).max(0.0));
    Some(format_wear_note(lim))
}

/// Fold any multiple wear-register limit notes in `notes` into one single
/// operation-wide note carrying the tightest (minimum) bound (#9911).
pub fn unify_wear_limit_notes(notes: &mut Vec<String>) {
    let mut first_idx = None;
    let mut min_lim = f64::INFINITY;
    let mut count = 0usize;
    for (i, n) in notes.iter().enumerate() {
        if let Some(rest) = n.strip_prefix(WEAR_NOTE_PREFIX)
            && let Some(num) = rest.split(" mm").next()
            && let Ok(v) = num.parse::<f64>()
            && v.is_finite()
        {
            first_idx.get_or_insert(i);
            min_lim = min_lim.min(v);
            count += 1;
        }
    }
    if count <= 1 {
        return;
    }
    if let Some(idx) = first_idx {
        let mut seen = false;
        let unified = format_wear_note(min_lim);
        let mut i = 0usize;
        notes.retain(|n| {
            let keep = if n.starts_with(WEAR_NOTE_PREFIX) {
                if !seen && i == idx {
                    seen = true;
                    true
                } else {
                    false
                }
            } else {
                true
            };
            i += 1;
            keep
        });
        if let Some(slot) = notes.iter_mut().find(|n| n.starts_with(WEAR_NOTE_PREFIX)) {
            *slot = unified;
        }
    }
}

/// Push the single operation-wide wear-register limit note when recorded,
/// unifying with any prior band's wear-limit note to keep one tightest bound.
pub(super) fn note_wear_limit(notes: &mut Vec<String>, limit: Option<f64>) {
    if let Some(msg) = wear_limit_note(limit) {
        say(notes, msg);
        unify_wear_limit_notes(notes);
    }
}

/// Smallest arc radius across `moves` (`f64::INFINITY` when none).
pub(super) fn min_arc_radius(moves: &[Move]) -> f64 {
    moves.iter().filter_map(arc_radius).filter(|r| r.is_finite()).fold(f64::INFINITY, f64::min)
}

/// The wear span of a ring entered or left by an arc: G41/G42 rides the
/// straight before the lead-in arc and G40 the straight after the
/// lead-out arc. `slice` marks the pass entry, lead-in, ring walk, and
/// lead-out. `center` is the cut-wall cutter-centre region used to prove
/// uncompensated wall clearance across the whole pass and opposing-wall
/// free width. Updates `wear_limit` with the tightest safe wear bound.
/// Returns `None` when neither end is a wear arc (`push_span` handles
/// straight leads).
pub(super) fn push_wear_arcs(
    b: &mut PathBuilder,
    center: &Region,
    p: &ContourParams,
    slice: PassSlice,
    wear_limit: &mut Option<f64>,
) -> Option<Result<(), GenError>> {
    let PassSlice { pass_at, lead_at, walk_at, out_at } = slice;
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
        let mut span_limit = f64::INFINITY;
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
            span_limit = span_limit.min(len);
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
            if !rad.is_finite() || rad + LATTICE_EPS < min_ext {
                return Err(refused_as(
                    p,
                    format!(
                        "needs an arc lead-{end} radius of at least {min_ext:.3} mm at ({:.3}, {:.3}) - the room law left {} mm",
                        s_c.x, s_c.y, fmt_short(rad, min_ext)
                    ),
                ));
            }
            span_limit = span_limit.min(rad);
        }
        let stand = check_closed_uncomp_moves(moves, center, p, pass_at, first, last, min_ext)?;
        span_limit = span_limit.min(stand);
        let z = f.from.z;
        if moves[first..=last]
            .iter()
            .any(|m| (m.from.z - z).abs() > 1e-9 || (m.to.z - z).abs() > 1e-9 || m.kind != MoveKind::Feed)
        {
            return Err(refused_as(p, "needs one planar feed walk between its leads"));
        }
        let programmed = true_up_wear(&moves[first..=last], p.tolerance, (arc_in, arc_out), (need_in, need_out), min_ext);
        if (!arc_in || !arc_out) && closed_seam_inward_turn(&programmed, (arc_in, arc_out), p.climb) > 0.03 {
            return Err(refused_as(
                p,
                format!(
                    "cannot engage or cancel with a Perpendicular lead at the inside corner ({:.3}, {:.3}) - a positive wear value would cut the neighbouring wall; move the start point onto a straight run or use Arc leads on both ends",
                    s_c.x, s_c.y
                ),
            ));
        }
        if let (Some(p0), Some(p1)) = (programmed.first(), programmed.last()) {
            span_limit = span_limit.min(move_len(p0)).min(move_len(p1));
        }
        span_limit = span_limit.min(min_arc_radius(&programmed));
        span_limit = wear_path_gap_limit(
            &programmed,
            (arc_in, arc_out),
            p.climb,
            span_limit,
            WallBound::Closed { center, inside: p.side == Side::Inside, tol: p.tolerance },
        );
        tighten_wear_limit(wear_limit, span_limit);
        push_wear_text(b, p, first, last, s_c, programmed)
    })
}

/// Run [`super::contour_comp_true::true_up`] on a wear span's centre moves,
/// falling back to `raw` if snapping joins shortened either straight
/// engage/cancel block below `need`, shrank a lead arc below `arc_need`,
/// or regressed arc radius accuracy.
pub(super) fn true_up_wear(raw: &[Move], tol: f64, arcs: (bool, bool), need: (f64, f64), arc_need: f64) -> Vec<Move> {
    let cand = super::contour_comp_true::true_up(raw, tol, arcs);
    let near = 1.5 * tol + 1e-4;
    let straight_ok = |has_arc: bool, m: Option<&Move>, min_len: f64| {
        let floor = if has_arc { min_len } else { (min_len - near).max(arc_need) };
        m.is_some_and(|m| m.arc.is_none() && move_len(m) + 1e-9 >= floor)
    };
    let arc_ok = |has: bool, m: Option<&Move>| {
        !has || m.and_then(arc_radius).is_some_and(|r| r.is_finite() && r + LATTICE_EPS >= arc_need)
    };
    let n = cand.len();
    let ends_ok = straight_ok(arcs.0, cand.first(), need.0)
        && straight_ok(arcs.1, cand.last(), need.1)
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
