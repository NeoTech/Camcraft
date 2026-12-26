//! Helper routines for closed/clipped contour piece emission with "Do not touch" (#3344).
//! Provenance: clean-room per-level keep-out checking for contour segments, picks, and exit retracts; no vendor material consulted.

use camcraft_sim::verify::AvoidSpec;

use super::arcs::Seg;
use super::contour::ContourParams;
use super::contour_avoid_clip::{Clip, clip_polyline, safe_walk, segs_clear_of, segs_cross_prior};
use super::contour_avoid_stock::Opened;
use super::contour_entry::{flatten, seam_leads};
use super::contour_step::Said;
use super::fillet::{Legal, fillet_corners};
use super::fillet_tally::FilletTally;
use super::lead_ext::extend_leads;
use super::ring::{Ring, dist};
use super::face::GenError;

#[path = "contour_avoid_piece_emit.rs"]
mod piece_emit;
pub(super) use piece_emit::push_open_piece;

use crate::geo2d::{Point2, Region};
use crate::links::LinkTally;

/// Mutable cross-band emission state shared by single-band and whole-model avoid contours.
pub(super) struct AvoidSink {
    pub said: Said,
    pub lead_notes: Vec<String>,
    pub tally: FilletTally,
    pub first_entry: bool,
    pub lifted: LinkTally,
    pub clipped_any: bool,
    pub blocked_any: bool,
    /// Tool-center cuts already posted, with the Z they reached (#8397).
    pub opened: Opened,
    /// Whether the previous cut dropped its tabbed lead-out (#8648).
    pub prev_dropped_out: bool,
}

impl Default for AvoidSink {
    fn default() -> Self {
        Self {
            said: Said::default(),
            lead_notes: Vec::new(),
            tally: FilletTally::default(),
            first_entry: true,
            lifted: LinkTally::default(),
            clipped_any: false,
            blocked_any: false,
            opened: Opened::default(),
            prev_dropped_out: false,
        }
    }
}

fn poly_closest(pts: &[Point2], q: Point2) -> Point2 {
    let mut best = (f64::INFINITY, pts.first().copied().unwrap_or(q));
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let ll = dx * dx + dy * dy;
        let t = if ll > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
        let f = Point2::new(a.x + dx * t, a.y + dy * t);
        let d2 = (f.x - q.x).powi(2) + (f.y - q.y).powi(2);
        if d2 < best.0 {
            best = (d2, f);
        }
    }
    best.1
}

pub(super) fn check_pick_clear(
    picked: Option<Point2>,
    exit_q: Option<Point2>,
    pts: &[Point2],
    ko_cut: &Region,
    ko_entry: &Region,
    avoid: &AvoidSpec,
) -> Result<(), GenError> {
    if let Some(q) = picked {
        let f = poly_closest(pts, q);
        if ko_cut.contains(f) || ko_entry.contains(f) {
            return Err(GenError::Invalid(format!(
                "start point ({:.3}, {:.3}) is blocked by protected 'Do not touch' {}",
                q.x, q.y, avoid.names_list()
            )));
        }
    }
    if let Some(q) = exit_q {
        let f = poly_closest(pts, q);
        if ko_cut.contains(f) || ko_entry.contains(f) {
            return Err(GenError::Invalid(format!(
                "exit point ({:.3}, {:.3}) is blocked by protected 'Do not touch' {}",
                q.x, q.y, avoid.names_list()
            )));
        }
    }
    Ok(())
}

/// Rotate an unclipped closed ring if `Lead::None` landed its start inside `ko_entry`.
pub(super) fn rotate_clear_start(pts: Vec<Point2>, ko_entry: &Region) -> Option<Vec<Point2>> {
    if pts.len() < 3 || !ko_entry.contains(pts[0]) {
        return Some(pts);
    }
    let open = if dist(pts[0], pts[pts.len() - 1]) <= 1e-9 { &pts[..pts.len() - 1] } else { &pts[..] };
    let m = open.len();
    for i in 0..m {
        let a = open[i];
        let b = open[(i + 1) % m];
        let mid = Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        if !ko_entry.contains(mid) {
            let mut v = Vec::with_capacity(m + 2);
            v.push(mid);
            for k in 1..=m {
                v.push(open[(i + k) % m]);
            }
            v.push(mid);
            return Some(v);
        }
    }
    None
}

/// One planned window of a ring: the polyline, its walk, the lead-in
/// start, the lead-in and the lead-out.
pub(super) type Window = (Vec<Point2>, Vec<Seg>, Point2, Vec<Seg>, Vec<Seg>);

#[allow(clippy::too_many_arguments)]
pub(super) fn plan_window_avoid(
    ring: &Ring,
    ke: (f64, f64),
    p: &ContourParams,
    legal_cut: &Legal,
    legal_entry: &Legal,
    ko_cut: &Region,
    ko_entry: &Region,
    prior_z: &[Vec<Point2>],
    sink: &mut AvoidSink,
) -> Option<Window> {
    let poly = ring.arc_between(ke.0, ke.1);
    if poly.len() < 2 {
        return None;
    }
    let mut walk = safe_walk(&poly, p, legal_cut, ko_cut);
    if super::tab_round::each_cut(p) {
        let (filleted, t) = fillet_corners(&walk, poly[0], p.tool_diameter * 0.5, p.tolerance, legal_cut);
        if segs_clear_of(poly[0], &filleted, ko_cut) {
            walk = filleted;
            sink.tally.add(t);
        }
    }
    let (mut entry, mut lead, mut lead_off) = seam_leads(&walk, &poly, p, legal_entry, &mut sink.lead_notes);
    let ext = extend_leads(entry, lead, lead_off, &walk, &poly, p, legal_entry, &mut sink.lead_notes);
    entry = ext.0;
    lead = ext.1;
    lead_off = ext.2;
    if !segs_clear_of(entry, &lead, ko_cut) || ko_entry.contains(entry) || segs_cross_prior(entry, &lead, prior_z) {
        lead.clear();
        entry = poly[0];
    }
    let end = poly[poly.len() - 1];
    let exit_end = flatten(end, &lead_off).last().copied().unwrap_or(end);
    if !segs_clear_of(end, &lead_off, ko_cut) || ko_entry.contains(exit_end) || segs_cross_prior(end, &lead_off, prior_z) {
        lead_off.clear();
    }
    Some((poly, walk, entry, lead, lead_off))
}

/// #8472: the open pieces of a tabbed level that an item trims: each cut
/// between two tabs of the ring, less the keep-out. A piece of the bare ring
/// has no tab, so it ran through all of them.
pub(super) fn tabbed_pieces(ring: &Ring, keeps: &[(f64, f64)], ko_cut: &Region) -> Vec<Vec<Point2>> {
    let cut = |&(a, e): &(f64, f64)| {
        let poly = ring.arc_between(a, e);
        if poly.len() < 2 {
            return Vec::new();
        }
        match clip_polyline(&poly, ko_cut, false) {
            Clip::Unclipped => vec![poly],
            Clip::AllBlocked => Vec::new(),
            Clip::Pieces(ps) => ps,
        }
    };
    keeps.iter().flat_map(cut).collect()
}
