//! #10337: exact raw-stock check for a constant-pose leaning first rapid.
//!
//! Law (d7) reads stock on a lattice of 0.2 to 0.5 mm cells, so a thin sliver
//! of raw stock beside a vertical edge (0.02 to 0.25 mm) can pass between the
//! points. On move 0 with no program ahead (`stock.prior` is `None`) and a
//! closed raw-stock shell (`stock.solid`), there are no prior cuts in the path.
//! Sweeping the judged cutter atoms directly against [`SolidIndex`] removes
//! the cell quantization error for that move.
//!
//! If a hit occurs while a part model is present and has any facet overlapping
//! the swept band's XY box at or above its overhang plane, this helper returns
//! `None` so the caller falls back to the lattice check (which applies
//! `part_over`). A miss against the closed raw-stock shell is always clear.
//!
//! Provenance: reuses [`SolidIndex`] and [`Cutter::atoms`] (textbook swept-atom
//! vs triangle mesh geometry); no vendor material consulted.

use super::super::midpose::{self, Pose};
use super::super::probe::{Atom, Cutter, Frame};
use super::super::solid_index::SolidIndex;
use super::super::types::{VerifyContext, Warning};
use super::super::upright::is_upright;
use super::{PLANE, withdraws};

use crate::cl::{Move, normalize_axis};
use crate::geometry::{Point3, Triangle};

/// Maximum move length for the exact sweep, mm (matches `PIECE` in
/// `rapid_stack_places.rs`; longer moves keep the existing `Unread` fail-closed path).
const MAX_RUN: f64 = 2000.0;

/// Exact verdict for a constant-pose leaning first rapid against closed raw stock.
///
/// - `None`: not eligible (or a part model may overhang a stock hit); caller
///   should run the existing lattice reading.
/// - `Some(None)`: proved clear of the closed raw-stock shell.
/// - `Some(Some(w))`: proved hit (`ShankHit` for steel above the flutes or a
///   pilot, `RapidInStock` for the cutting edge).
pub(super) fn exact_first_rapid_hit(
    cx: &VerifyContext<'_>,
    solid: &[Triangle],
    at: usize,
    m: &Move,
    pose: (Pose, Pose),
) -> Option<Option<Warning>> {
    let run = (m.to.x - m.from.x).hypot(m.to.y - m.from.y).hypot(m.to.z - m.from.z);
    if at != 0
        || m.arc.is_some()
        || midpose::change(pose.0, pose.1).is_some()
        || withdraws(m, pose).is_some()
        || !(m.from.is_finite() && m.to.is_finite())
        || !run.is_finite()
        || run > MAX_RUN
        || !(cx.gouge_tol.is_finite()
            && cx.model_excess.is_finite()
            && cx.stock_top_z.is_finite()
            && cx.tool.radius.is_finite()
            && cx.tool.radius > 0.0)
    {
        return None;
    }
    let axis = pose.1.and_then(normalize_axis)?;
    if is_upright(&axis) {
        return None;
    }
    let cutter = Cutter::judged(cx.tool, cx.cutter);
    let atoms = cutter.atoms();
    if atoms.is_empty() {
        return None;
    }
    let mut index = SolidIndex::build(solid)?;
    let grow = cx.model_excess.max(0.0);
    let steel_allow = cx.gouge_tol.max(0.0);
    let edge_allow = steel_allow.min(0.5 * cx.tool.radius);
    let fl = cutter.flute_len;
    let pilot_top = cutter.pilot_top();
    let keep = |a: &&Atom, allow: f64| a.z1 > a.z0 && a.rho_max() + grow - allow > 0.0;
    let (pilot, rest): (Vec<_>, Vec<_>) = atoms.iter().copied().partition(|a| pilot_top > 0.0 && a.z1 <= pilot_top + 1e-9);
    let (edge, body): (Vec<_>, Vec<_>) = rest.into_iter().partition(|a| a.z0 < fl);
    let steel: Vec<Atom> = pilot.into_iter().chain(body).filter(|a| keep(&a, steel_allow)).collect();
    let edge: Vec<Atom> = edge.into_iter().filter(|a| keep(&a, edge_allow)).collect();
    let fr = Frame::new(m.from, Some(axis));
    let d = fr.local(m.to);
    if !steel.is_empty() && index.hits_lo(&fr, d, &steel, 0.0, steel_allow, grow, &[], &[], false, &[]) {
        if may_have_overhang(cx, &fr, d, &steel, grow) {
            return None;
        }
        return Some(Some(Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }));
    }
    if !edge.is_empty() && index.hits_lo(&fr, d, &edge, 0.0, edge_allow, grow, &[], &[], false, &[]) {
        if may_have_overhang(cx, &fr, d, &edge, grow) {
            return None;
        }
        return Some(Some(Warning::RapidInStock { at }));
    }
    Some(None)
}

/// Whether `cx.model` has any facet overlapping the swept XY box of `atoms`
/// with a vertex at or above the band's overhang plane.
fn may_have_overhang(cx: &VerifyContext<'_>, fr: &Frame, d: [f64; 3], atoms: &[Atom], grow: f64) -> bool {
    let Some(model) = cx.model else { return false };
    let z0 = atoms.iter().map(|a| a.z0).fold(f64::INFINITY, f64::min);
    let z1 = atoms.iter().map(|a| a.z1).fold(f64::NEG_INFINITY, f64::max);
    let r = atoms.iter().map(Atom::rho_max).fold(0.0, f64::max) + grow;
    let (p0, p1) = (fr.up(z0), fr.up(z1));
    let e = fr.end(d);
    let pts = [p0, p1, Point3::new(p0.x + e.x, p0.y + e.y, p0.z + e.z), Point3::new(p1.x + e.x, p1.y + e.y, p1.z + e.z)];
    let x0 = pts.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) - r;
    let x1 = pts.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max) + r;
    let y0 = pts.iter().map(|p| p.y).fold(f64::INFINITY, f64::min) - r;
    let y1 = pts.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max) + r;
    let high = pts.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max) + r;
    let plane = (high.min(cx.stock_top_z) / PLANE).ceil() * PLANE;
    model.iter().any(|t| {
        let tx0 = t.a.x.min(t.b.x).min(t.c.x);
        let tx1 = t.a.x.max(t.b.x).max(t.c.x);
        let ty0 = t.a.y.min(t.b.y).min(t.c.y);
        let ty1 = t.a.y.max(t.b.y).max(t.c.y);
        let tz1 = t.a.z.max(t.b.z).max(t.c.z);
        !(tx1 < x0 || tx0 > x1 || ty1 < y0 || ty0 > y1 || tz1 < plane)
    })
}
