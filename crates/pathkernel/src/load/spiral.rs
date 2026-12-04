//! Offset rings as one continuous spiral (#3933): constant engagement on
//! the rings of a closed pocket. The levels of the cutter-centre area are
//! spaced by the engagement law (`spiral_law.rs`), and each chain of nested
//! levels is cut as one curve (`spiral_walk.rs`): the core level as one
//! lap, then one revolution from each level into the next one out, traced
//! through the offsets between the two (`spiral_morph.rs`, #4714).
//! The spiral of the outer chain ends on the seam of the wall ring at the
//! finish offset, and the wall ring is cut last as one lap from that seam.
//! Where the levels branch (two lobes), each lobe is a spiral of its own,
//! cut before the level that joins them; where the first level in is in
//! pieces, the law adds a joined level before the wall ring (#4852), so the
//! last spiral still ends on its seam. Where the spiral cannot be made,
//! the stage says why, and the rings are cut one by one (`rings.rs`) with
//! a named fallback.
//! Provenance: contour-parallel offsets of the cutter-centre area (Held,
//! "On the Computational Geometry of Pocket Machining", LNCS 500, 1991);
//! consecutive offsets blended into one spiral (Held & Spielberger 2009,
//! Computer-Aided Design 41(7)); the spacing for a constant engagement
//! (Stori & Wright 2000, J. Manuf. Systems 19(3)); the maintainer's
//! decision on #3933 (2026-11-28). The tree of levels, the guards and the
//! reasons are ours. No vendor material consulted.

use super::law::{Read, Stock, read};
use super::rings::geo;
use super::spiral_law::law_depths;
use super::spiral_morph::Band;
use super::spiral_walk::{Walk, chain, signed, tree};
#[cfg(test)]
use super::spiral_walk::Node;
use super::stage::{FRESH_CUT, Outcome, beside, finish, on_span};
use super::{Controlled, OrderedSet, PLAN_TOL};
use crate::frame::PlanePoint;
use crate::guide::{Curve, Family, MarkKind};
use crate::order::StartSide;
use crate::region::PlanarRegion;
use crate::verdict::{Gap, Note, Refusal, Stage, Verdict};
use crate::{Point2, Region, to_loops};

/// Over-limit reason: a cut of the spiral that reads above the load.
pub const SPIRAL_CORNER: &str =
    "the spiral spacing holds the load on round stretches only: a sharp corner of the rings reads above it; use Adaptive or round the corner";

/// Note reason: a revolution that cannot stay in the band between its two
/// rings; the spiral breaks there.
pub const SPIRAL_BREAK: &str =
    "a revolution from one ring into the next cannot stay in the band between the two rings: the spiral breaks, and the next ring is a cut of its own (the link stage proves the hop)";

/// The fallback's names: the asked spiral and the rings one by one.
pub(super) const SPIRAL_ASKED: &str = "offset rings as one spiral";
pub const SPIRAL_FALLBACK: &str = "offset rings one by one";

/// Why the spiral is not made (the fallback's reason): the rings are cut
/// one by one.
pub(super) const NOT_INSIDE: &str = "the passes start outside: the spiral grows from the core out";
pub(super) const OPEN_SIDE: &str = "the area has a stock edge: the rings are not closed levels of the walls";
pub(super) const LOAD_ABOVE_HALF: &str = "the optimal load is above half the tool diameter";
pub(super) const NOT_PLAIN: &str = "the guide has curves that are not plain rings (exact circles or other families)";
pub(super) const NOT_ONE_AREA: &str = "the area has an island or more than one piece";
pub(super) const NO_WALL_RING: &str = "no single wall ring at the finish offset";
pub(super) const NOT_NESTED: &str = "a level of the area is not inside the level before it";
pub(super) const TOO_DEEP: &str = "the levels branch too many times";
pub(super) const LEAVES_AREA: &str = "the spiral leaves area of the pocket uncut that the rings cut";

/// The ring edges are split to this share of the load width before the
/// morph, so that a revolution follows its rings, not chords across them.
const DENSE_PER_AE: f64 = 0.25;
/// The most area (mm2) that the spiral may leave uncut beyond the rings.
const LEFT_TOL: f64 = 0.1;
/// The core level stands at most this share of the tool radius in from the
/// deepest point: its lap after the entry then has much of the tool's own
/// last disc beside it (a round core reads near the load, not as a slot).
const CORE_PER_R: f64 = 0.5;

/// The area of `center` that a tool of radius `r` on `paths` leaves uncut.
fn left(center: &Region, paths: &[Vec<Point2>], r: f64) -> Result<f64, Refusal> {
    Ok(geo(center.difference(&geo(Region::sweep(paths, r))?))?.area().max(0.0))
}

fn closed_walk(c: &Curve) -> Vec<Point2> {
    let mut pts: Vec<Point2> = c.pts().iter().map(PlanePoint::at).collect();
    if c.closed()
        && let Some(&f) = pts.first()
    {
        pts.push(f);
    }
    pts
}

fn cap(load: f64) -> f64 {
    load * (1.0 + PLAN_TOL)
}

/// The spiral plan of the ordered rings `s` at `load` (ae/D), or why there
/// is none (`Ok(Err(why))`: the caller cuts the rings one by one).
pub(crate) fn control(s: &OrderedSet, p: &PlanarRegion, stock: &Stock, load: f64, r: f64) -> Result<Result<Verdict<Controlled>, &'static str>, Refusal> {
    let ae = load * 2.0 * r;
    let curves = s.curves();
    let center = p.center();
    let tol = (0.01 * r).max(0.01);
    let why = if s.resolved() != StartSide::Inside {
        Some(NOT_INSIDE)
    } else if !p.stock_edge().is_empty() {
        Some(OPEN_SIDE)
    } else if !(ae > 0.0 && ae <= r) {
        Some(LOAD_ABOVE_HALF)
    } else if curves.iter().any(|c| c.family() != Family::Ring || c.arc().is_some() || c.lead().is_some()) {
        Some(NOT_PLAIN)
    } else if center.loops().len() != 1 {
        Some(NOT_ONE_AREA)
    } else {
        None
    };
    if let Some(why) = why {
        return Ok(Err(why));
    }
    let walls = center.loops();
    let at_wall: Vec<usize> = (0..curves.len())
        .filter(|&i| curves[i].closed() && curves[i].pts().iter().all(|q| to_loops(q.at(), walls) <= tol))
        .collect();
    let [wi] = at_wall.as_slice() else { return Ok(Err(NO_WALL_RING)) };
    let wall = &curves[*wi];
    let z = wall.pts().first().map_or(0.0, PlanePoint::depth);
    let rim = r + 0.75 * stock.cell_size();
    let depths = match law_depths(center, ae, (r, rim), CORE_PER_R * r)? {
        Ok(d) => d,
        Err(why) => return Ok(Err(why)),
    };
    let wall_pts: Vec<Point2> = wall.pts().iter().map(PlanePoint::at).collect();
    let nodes = match tree(center, &depths, wall_pts.clone(), DENSE_PER_AE * ae)? {
        Ok(n) => n,
        Err(why) => return Ok(Err(why)),
    };
    let band = Band { center: center.clone(), depths: depths.clone(), ae, fine: DENSE_PER_AE * ae, ccw: signed(&wall_pts) > 0.0 };
    let mut w = Walk { fine: DENSE_PER_AE * ae, band: Some(band), refused: None, breaks: Vec::new(), done: Vec::new(), cur: Vec::new(), core: Vec::new(), k: 0, at: None };
    let seam = match chain(&nodes, 0, &mut w, 0) {
        Ok(k) => k,
        Err(why) => return Ok(Err(why)),
    };
    if let Some(e) = w.refused.take() {
        return Err(e);
    }
    w.cut();
    // The wall ring: the guide's own curve, restarted at the seam.
    let seam = seam.min(wall_pts.len().saturating_sub(1));
    let ring: Vec<PlanePoint> = wall.pts()[seam..].iter().chain(&wall.pts()[..seam]).copied().collect();
    let mut out: Vec<Curve> = Vec::with_capacity(w.done.len() + 1);
    let mut cores: Vec<Vec<Point2>> = Vec::new();
    for piece in &w.done {
        let pp: Result<Vec<PlanePoint>, Refusal> = piece.pts.iter().map(|q| PlanePoint::new(*q, z)).collect();
        out.push(Curve::new(pp?, None, false, piece.k, Family::Ring)?);
        cores.push(piece.core.clone());
    }
    out.push(wall.with_points(ring)?);
    cores.push(Vec::new());
    // The completeness guard: the spiral never leaves area that the rings cut.
    let mine: Vec<Vec<Point2>> = out.iter().map(closed_walk).collect();
    let theirs: Vec<Vec<Point2>> = curves.iter().map(closed_walk).collect();
    if left(center, &mine, r)? > left(center, &theirs, r)? + LEFT_TOL {
        return Ok(Err(LEAVES_AREA));
    }
    let reads = read(stock, &out, r);
    let cap = cap(load);
    // The wall ring's marks go with it; a full-width stretch with no read
    // above the cap is resolved.
    let last = out.len().saturating_sub(1);
    let marks = s
        .marks()
        .iter()
        .filter(|m| m.curve() == *wi)
        .filter(|m| m.kind() != MarkKind::FullWidth || reads.iter().any(|rd| rd.curve == last && rd.load > cap && on_span(m, rd.at)))
        .map(|m| m.clone().renumber(last))
        .collect();
    let reason = |rd: &Read| -> &'static str {
        let core = cores.get(rd.curve).is_some_and(|c| c.windows(2).any(|s| crate::seg_dist(rd.at, s[0], s[1]) <= 1e-6));
        if core && !beside(&out, rd.curve, rd.at, 2.0 * r + tol) { FRESH_CUT } else { SPIRAL_CORNER }
    };
    let v = finish(s, Outcome { curves: Some(out.clone()), marks, reads }, load, "offset spiral", reason)?;
    Ok(Ok(with_breaks(v, &w.breaks)?))
}

/// The verdict `v` with the breaks of the spiral (#3933): none leaves it
/// as it is. A break marks the result incomplete (the maintainer's
/// decision of 2026-11-29): one named gap for each break, at its place,
/// with [`SPIRAL_BREAK`]. One status line note gives their count and the
/// first place. A fallback of a done verdict stays named as a note, and a
/// refused verdict stays refused.
fn with_breaks<T>(v: Verdict<T>, breaks: &[Point2]) -> Result<Verdict<T>, Refusal> {
    let Some(first) = breaks.first() else { return Ok(v) };
    let text = format!("offset spiral: {} break(s), the first at ({:.3}, {:.3}): {SPIRAL_BREAK}", breaks.len(), first.x, first.y);
    let note = Note::new(Stage::Load, text)?;
    let named = breaks.iter().map(|b| Gap::named(Stage::Load, *b, SPIRAL_BREAK)).collect::<Result<Vec<_>, _>>()?;
    Ok(match v {
        Verdict::Done { out, fallbacks, notes } => {
            let mut inc = Verdict::incomplete(Stage::Load, out, named)?;
            for fb in fallbacks {
                inc = inc.with_fallback(fb);
            }
            with_notes(inc, notes.into_iter().chain([note]))
        }
        Verdict::Incomplete { out, gaps, notes } => {
            let all = gaps.list().iter().copied().chain(named).collect();
            with_notes(Verdict::incomplete(Stage::Load, out, all)?, notes.into_iter().chain([note]))
        }
        r @ Verdict::Refused(_) => r,
    })
}

/// The incomplete verdict `v` with the notes `more` after its own.
fn with_notes<T>(v: Verdict<T>, more: impl IntoIterator<Item = Note>) -> Verdict<T> {
    match v {
        Verdict::Incomplete { out, gaps, mut notes } => {
            notes.extend(more);
            Verdict::Incomplete { out, gaps, notes }
        }
        other => other,
    }
}

#[cfg(test)]
#[path = "spiral_tests.rs"]
mod tests;
