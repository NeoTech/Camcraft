//! Issue #7112: a mark's depth, shank, holder and rapid convictions against the raw stock, re-read on the surface the setup's earlier operations SURELY left (a faced top): the mark budget is measured from the surface the mark is cut into, and the rest of the tool must clear that surface - our own design notes on the dexel model; no vendor material consulted.

use super::Cutter;
use super::prior::{past_the_stock, prior_surface};
use super::types::Warning;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::stock_sim::Columns;

/// The sagitta an arc is read at; its chords stand inside the arc by at
/// most this, so each disc is widened by it.
const CHORD: f64 = 1e-3;

/// A move read in more sub-steps than this keeps its conviction.
const MAX_STEPS: f64 = 100_000.0;

/// `warns` without the `Gouge` convictions of a mark on the stock that
/// the program ahead already made legal: the move's tip stands no more
/// than `budget` (less `tol`) under the HIGHEST column of `prior` that
/// the cutter's disc of radius `tool_r` covers, at every sub-step.
///
/// Every point of the cutter stands at or above its tip, and every
/// column under the disc at or below that highest one, so the cutter is
/// nowhere more than `budget` under the stock as the program ahead left
/// it. `prior` must be the sure grid (each column an upper bound of its
/// cell). A disc that covers no column, a height that is not a number,
/// a posed move or an input that is not a finite length leaves the
/// conviction standing: an unknown prior is the raw stock.
pub fn acquit_marks_by_prior(path: &Toolpath, prior: &Columns<'_>, tool_r: f64, budget: f64, tol: f64, warns: &mut Vec<Warning>) {
    let sane = |v: f64| v.is_finite() && v >= 0.0;
    if !(sane(tool_r) && tool_r > 0.0 && sane(budget) && sane(tol)) {
        return;
    }
    warns.retain(|w| {
        let Warning::Gouge { at } = *w else { return true };
        path.moves.get(at).is_none_or(|m| !within_budget(m, prior, tool_r, budget, tol))
    });
}

/// #9148: `warns` without the shank, holder and rapid convictions of a mark on
/// the stock ([`super::stack_hits`]'s findings) that the program ahead
/// already made safe.
///
/// - `ShankHit` on a feed move: every shank and holder band of `cutter`
///   stands over the HIGHEST column of `prior` under its own disc, at
///   every sub-step.
/// - `RapidInPart`: the same bands, and the cutting edge too. On a
///   straight lift out of the cut before it, the edge starts in that
///   cut's own kerf, which the depth law judged; the flutes' top over
///   the surface is what keeps the lift clear.
///
/// `prior` must be the sure grid, and an unknown prior is the raw stock,
/// as [`acquit_marks_by_prior`] reads both. A disc wholly past the stock
/// is over air ([`past_the_stock`]).
pub fn acquit_mark_stack_by_prior(path: &Toolpath, prior: &Columns<'_>, cutter: &Cutter, tool_r: f64, warns: &mut Vec<Warning>) {
    let bands: Vec<(f64, f64)> =
        cutter.shank_bands().into_iter().chain(cutter.holder_bands()).filter(|b| b.2 > 0.0).map(|(above, r, _)| (above, r)).collect();
    let sane = |v: f64| v.is_finite() && v >= 0.0;
    if !(sane(tool_r) && tool_r > 0.0 && bands.iter().all(|b| sane(b.0) && sane(b.1))) {
        return;
    }
    // The whole tool: its edge at the tip, then the bands over it.
    let whole: Vec<(f64, f64)> = std::iter::once((0.0, tool_r)).chain(bands.iter().copied()).collect();
    // Out of a kerf: the edge's column above its own top.
    let lifted: Vec<(f64, f64)> = std::iter::once((cutter.flute_len, tool_r)).chain(bands.iter().copied()).collect();
    warns.retain(|w| {
        let (at, rapid) = match *w {
            Warning::ShankHit { at, .. } => (at, false),
            Warning::RapidInPart { at } => (at, true),
            _ => return true,
        };
        let Some(m) = path.moves.get(at) else { return true };
        if rapid != (m.kind == MoveKind::Rapid) {
            return true;
        }
        let read = match rapid {
            false => &bands,
            true if out_of_the_cut(path, at) => &lifted,
            true => &whole,
        };
        !clears(m, prior, read)
    });
}

/// Whether move `at` lifts straight up from where a cutting move ended.
fn out_of_the_cut(path: &Toolpath, at: usize) -> bool {
    let (Some(m), Some(cut)) = (path.moves.get(at), at.checked_sub(1).and_then(|i| path.moves.get(i))) else { return false };
    m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z >= m.from.z && cut.kind != MoveKind::Rapid && cut.to == m.from
}

/// Whether the whole of `m` stands within `budget` of the prior surface.
fn within_budget(m: &Move, prior: &Columns<'_>, tool_r: f64, budget: f64, tol: f64) -> bool {
    every_disc(m, prior, |mid, pad, z| prior_surface(prior, mid, tool_r + pad).is_some_and(|top| z >= top - budget - tol))
}

/// Whether every `(height above the tip, radius)` of `discs` stands at or
/// over the prior surface under it, all along `m`.
fn clears(m: &Move, prior: &Columns<'_>, discs: &[(f64, f64)]) -> bool {
    every_disc(m, prior, |mid, pad, z| {
        discs.iter().all(|&(above, r)| match prior_surface(prior, mid, r + pad) {
            Some(top) => z + above >= top,
            None => past_the_stock(prior, mid, r + pad),
        })
    })
}

/// `ok(middle, padding, lowest tip Z)` at every sub-step of an upright
/// `m`: a disc at the sub-step's middle, widened by the padding, covers
/// the disc everywhere on it. A posed move, or one no step count can
/// read, is `false`.
fn every_disc(m: &Move, prior: &Columns<'_>, ok: impl Fn(Point2, f64, f64) -> bool) -> bool {
    if m.axis.is_some_and(|a| !(a[0].abs() < 1e-9 && a[1].abs() < 1e-9 && a[2] > 0.0)) {
        return false; // a posed tool is no column reading
    }
    let step = prior.cell().max(CHORD);
    m.segments3(CHORD).into_iter().all(|(a, b)| {
        let len = (b.x - a.x).hypot(b.y - a.y);
        let n = (len / step).ceil().max(1.0);
        if !(n.is_finite() && n <= MAX_STEPS) {
            return false;
        }
        let at = |t: f64| (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
        let steps = n as usize;
        (0..steps).all(|i| {
            let (p, q) = (at(i as f64 / n), at((i + 1) as f64 / n));
            let mid = Point2::new(0.5 * (p.0 + q.0), 0.5 * (p.1 + q.1));
            ok(mid, 0.5 * (q.0 - p.0).hypot(q.1 - p.1) + CHORD, p.2.min(q.2))
        })
    })
}

#[cfg(test)]
#[path = "prior_mark_tests.rs"]
mod tests;
