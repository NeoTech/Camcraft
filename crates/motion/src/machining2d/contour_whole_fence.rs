//! Whole-model 2D contour (#2677): the bands are planned first and emitted
//! last, so that each band's lead room knows the rings that the other bands
//! cut on a level it cuts too. A grown ring that takes the levels above its
//! first level ([`super::contour_whole_reach::reach_up`]) can share a plane
//! with a ring of an earlier band, and a lead longer than the gap between the
//! two rings crosses the other ring at that plane (the verifier's `Crossing`
//! law). A thin fence around each such ring is added to the band's lead room,
//! so the lead fitter shortens, reseats or refuses the lead by name. Provenance:
//! polygon offset and union from textbook computational geometry, the planar
//! no-crossing rule of tool path verification; no vendor material consulted.

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::{Loop, Point2, Region};

use super::contour::{PreparedBand, emit_band, finish_contour};
use super::contour_depth::Ladder;
use super::contour_params::ContourParams;
use super::contour_step::Said;
use super::contour_whole_reach::band_sweep;
use super::tab_band::line_up;
use super::face::GenError;
use super::fillet_tally::FilletTally;

use super::lead_fit::LEAD_SLACK;

const SAME_LEVEL: f64 = 1e-6;
/// Half the width (mm) of the fence around another band's ring. It is ten
/// times the lead fitter's largest slack (5 um) and wider than its 0.02 mm
/// sample step, so no sampled lead steps over it.
const FENCE_HALF_WIDTH: f64 = 0.05;
/// Half the width (mm) of the gap the fence keeps around the band's own
/// rings: a ring of another band that runs on one of them is a touch, not a
/// crossing, and a fence there would close the lead's own start.
const OWN_GAP: f64 = 2.0 * FENCE_HALF_WIDTH;
/// Chord-flattening margin (mm) kept between a shrunk `own_gap` cutout and
/// the adjacent ring, on top of [`LEAD_SLACK`]. `band_sweep` uses
/// `Region::offset` (`ARC_TOL_UNITS = 0.005 mm`), so leaving both margins
/// strictly inside `step` prevents a sampled or flattened lead from touching
/// the neighbouring ring.
const FENCE_CHORD_MARGIN: f64 = 0.005;

fn dist2_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd <= f64::EPSILON { 0.0 } else { (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0) };
    let (ex, ey) = (a.x + t * dx - p.x, a.y + t * dy - p.y);
    ex * ex + ey * ey
}

fn segs_cross(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    let o = |p: Point2, q: Point2, r: Point2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let (oa, ob, oc, od) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
    oa != 0.0 && ob != 0.0 && oc != 0.0 && od != 0.0 && (oa > 0.0) != (ob > 0.0) && (oc > 0.0) != (od > 0.0)
}

/// Smallest XY distance between two closed loops, returning `None` if two
/// edges properly cross (never treat a crossing ring as a shared touch) and
/// `Some(OWN_GAP + FENCE_HALF_WIDTH)` immediately when their bounding boxes
/// are farther apart.
fn loop_gap_dist(a: &Loop, b: &Loop) -> Option<f64> {
    let limit = OWN_GAP + FENCE_HALF_WIDTH;
    let (pa, pb) = (a.points(), b.points());
    if pa.is_empty() || pb.is_empty() {
        return Some(limit);
    }
    let bounds = |pts: &[Point2]| {
        pts.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |(x0, y0, x1, y1), p| {
            (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y))
        })
    };
    let (ax0, ay0, ax1, ay1) = bounds(pa);
    let (bx0, by0, bx1, by1) = bounds(pb);
    if ax1 + limit < bx0 || bx1 + limit < ax0 || ay1 + limit < by0 || by1 + limit < ay0 {
        return Some(limit);
    }
    let mut best2 = limit * limit;
    for i in 0..pa.len() {
        let (a0, a1) = (pa[i], pa[(i + 1) % pa.len()]);
        for j in 0..pb.len() {
            let (b0, b1) = (pb[j], pb[(j + 1) % pb.len()]);
            if segs_cross(a0, a1, b0, b1) {
                return None;
            }
            let d2 = dist2_seg(a0, b0, b1)
                .min(dist2_seg(a1, b0, b1))
                .min(dist2_seg(b0, a0, a1))
                .min(dist2_seg(b1, a0, a1));
            if d2 < best2 {
                best2 = d2;
            }
        }
    }
    Some(best2.sqrt())
}

/// The gap (mm) around the rings of `me` that the fence of `ring` keeps.
/// Uses the actual geometric clearance between `ring` and `me.band.loops`
/// instead of assuming `other.leave - me.leave` (#9728): a wider stepped
/// flange in `contour_finish_whole` can sit `0.12..0.16 mm` from an upper
/// band while `other.leave <= me.leave`. A ring within `SAME_LEVEL` (shared
/// ring, not properly crossing) or at least `OWN_GAP + FENCE_HALF_WIDTH` away
/// keeps [`OWN_GAP`]. Closer distinct rings shrink the gap so `gap +
/// LEAD_SLACK + FENCE_CHORD_MARGIN < step`; `None` omits the cutout so
/// `plan_leads` refuses crossing leads bare.
fn own_gap(me: &PreparedBand, ring: &Loop) -> Option<f64> {
    let mut step = OWN_GAP + FENCE_HALF_WIDTH;
    for l in &me.loops {
        step = step.min(loop_gap_dist(l, ring)?);
    }
    if step <= SAME_LEVEL || step >= OWN_GAP + FENCE_HALF_WIDTH {
        return Some(OWN_GAP);
    }
    let ceiling = step - LEAD_SLACK - FENCE_CHORD_MARGIN;
    (ceiling > SAME_LEVEL).then(|| (step * 0.5).min(ceiling))
}

/// One band, planned and not yet emitted.
pub(super) struct Planned {
    pub band: PreparedBand,
    pub lad: Ladder,
    pub pick: Option<(usize, Point2)>,
    pub exit: Option<(usize, Point2)>,
}

/// The emit state a band writes to.
pub(super) struct Sink<'a> {
    pub said: &'a mut Said,
    pub lead_notes: &'a mut Vec<String>,
    pub tally: &'a mut FilletTally,
}

fn shares(a: &[f64], b: &[f64]) -> bool {
    a.iter().any(|&z| b.iter().any(|&w| (z - w).abs() <= SAME_LEVEL))
}

/// The lead room of band `i`: its center, with a fence around each ring of
/// another band that is cut on a level band `i` cuts. `None` when no other
/// band shares a level (the room is the center, as before #2677). On the
/// Outside side the center is the region a lead stays out of, so the fence
/// joins it; on the Inside side (#4303's radial bands) it is the region a
/// lead stays in, so the fence is cut out of it.
pub(super) fn room(planned: &[Planned], i: usize, inside: bool) -> Result<Option<Region>, GenError> {
    let Some(me) = planned.get(i) else { return Ok(None) };
    let mut fence = Region::empty();
    let mut close = Region::empty();
    for (j, other) in planned.iter().enumerate() {
        if j == i {
            continue;
        }
        for (k, l) in other.band.loops.iter().enumerate() {
            let levels = other.lad.per_ring.get(k).map_or(&[][..], |v| v.as_slice());
            if !shares(levels, &me.lad.zs) {
                continue;
            }
            let gap = own_gap(&me.band, l);
            let ring = Region::new(vec![l.clone()])?;
            let sweep = band_sweep(&ring, FENCE_HALF_WIDTH)?;
            if gap.is_none_or(|g| g < OWN_GAP) {
                let piece = match gap {
                    Some(g) => sweep.difference(&band_sweep(&me.band.center, g)?)?,
                    None => sweep,
                };
                close = close.union(&piece)?;
            } else {
                fence = fence.union(&sweep)?;
            }
        }
    }
    if fence.is_empty() && close.is_empty() {
        return Ok(None);
    }
    let mut fence = fence.difference(&band_sweep(&me.band.center, OWN_GAP)?)?;
    if !close.is_empty() {
        fence = fence.union(&close)?;
    }
    if inside {
        return Ok(Some(me.band.center.difference(&fence)?));
    }
    Ok(Some(me.band.center.union(&fence)?))
}

/// Emit every planned band in order into `b`, each with its fenced lead room,
/// and empty `planned`.
pub(super) fn flush(
    b: &mut PathBuilder,
    planned: &mut Vec<Planned>,
    p: &ContourParams,
    sink: &mut Sink<'_>,
) -> Result<(), GenError> {
    // The whole-model bands are cut from the Outside side (#2677).
    let rooms = (0..planned.len()).map(|i| room(planned, i, false)).collect::<Result<Vec<_>, _>>()?;
    for (pl, room) in planned.iter_mut().zip(rooms) {
        pl.band.room = room;
    }
    // #2562: each band's tabbed cuts keep off the tabs of the bands below.
    line_up(planned, p);
    for pl in planned.drain(..) {
        emit_band(b, &pl.band, p, &pl.lad, pl.pick, pl.exit, sink.said, sink.lead_notes, sink.tally)?;
    }
    Ok(())
}

/// The planned depth bands of one whole-model contour and its emit state
/// (#4308): planned once, emitted later, so that the radial finish bands
/// can fence each other's rings before any of them is emitted.
pub(super) struct WholePlan {
    pub b: PathBuilder,
    pub planned: Vec<Planned>,
    pub walked: Vec<Region>,
    pub said: Said,
    pub tally: FilletTally,
    pub lead_notes: Vec<String>,
    /// A start or exit pick that matched no ring, refused after the emit.
    pub pending: Option<GenError>,
}

impl WholePlan {
    /// Emit every band with the rooms fenced among its own bands.
    pub(super) fn finish(self, p: &ContourParams) -> Result<Toolpath, GenError> {
        let rooms = (0..self.planned.len()).map(|i| room(&self.planned, i, false)).collect::<Result<Vec<_>, _>>()?;
        self.emit_with(rooms, p)
    }

    /// Emit every band in order with the given lead rooms, then finish the path.
    pub(super) fn emit_with(mut self, rooms: Vec<Option<Region>>, p: &ContourParams) -> Result<Toolpath, GenError> {
        for (pl, room) in self.planned.iter_mut().zip(rooms) {
            pl.band.room = room;
        }
        line_up(&mut self.planned, p);
        super::contour_tab_at::check(&self.planned, p)?; // #7882: before any band is emitted
        for pl in self.planned.drain(..) {
            emit_band(&mut self.b, &pl.band, p, &pl.lad, pl.pick, pl.exit, &mut self.said, &mut self.lead_notes, &mut self.tally)?;
        }
        if let Some(e) = self.pending {
            return Err(e);
        }
        finish_contour(self.b, self.lead_notes, &self.tally, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(half: f64) -> Loop {
        Loop::new(vec![
            Point2::new(-half, -half),
            Point2::new(half, -half),
            Point2::new(half, half),
            Point2::new(-half, half),
        ])
        .expect("square")
    }

    fn band(half: f64) -> PreparedBand {
        let lp = square(half);
        PreparedBand {
            center: Region::new(vec![lp.clone()]).expect("region"),
            prog: None,
            loops: vec![lp],
            plan: Vec::new(),
            room: None,
            below: Vec::new(),
            above: Vec::new(),
            prior: Vec::new(),
        }
    }

    #[test]
    fn own_gap_uses_ring_geometry_and_rejects_proper_crossings() {
        let me = band(10.0);
        // Same ring (0.0) and far ring (0.16 >= OWN_GAP + FENCE_HALF_WIDTH) keep OWN_GAP.
        assert_eq!(own_gap(&me, &square(10.0)), Some(OWN_GAP));
        assert_eq!(own_gap(&me, &square(10.16)), Some(OWN_GAP));
        // Stepped flange 0.12 and 0.14 mm wider shrink the gap by actual clearance.
        let g12 = own_gap(&me, &square(10.12)).expect("0.12 gap");
        assert!((g12 - 0.06).abs() < 1e-9, "0.12 -> {g12}");
        let g14 = own_gap(&me, &square(10.14)).expect("0.14 gap");
        assert!((g14 - 0.07).abs() < 1e-9, "0.14 -> {g14}");
        // Too close to leave room after slack + chord margin -> None.
        assert_eq!(own_gap(&me, &square(10.008)), None);
        // Properly crossing rectangle (edges intersect in X) -> None.
        let cross = Loop::new(vec![
            Point2::new(-12.0, -5.0),
            Point2::new(12.0, -5.0),
            Point2::new(12.0, 5.0),
            Point2::new(-12.0, 5.0),
        ])
        .expect("cross");
        assert_eq!(own_gap(&me, &cross), None);
    }
}
