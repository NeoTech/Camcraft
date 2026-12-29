//! V-carve walk (#1443): roll the inscribed circle once around each
//! loop of the outline and keep the tool positions, refined until the
//! straight moves between them follow the true locus within the chord
//! tolerance.
//!
//! Provenance: adaptive midpoint subdivision of a parametric curve
//! (numerical-analysis textbooks) over the tangent-circle samples of
//! `vcarve_axis`; the walk of the boundary that covers each branch of
//! the medial axis from its two walls follows from the contact map of
//! the medial axis transform (Choi, Choi and Moon, 1997). Our own code.
//! No vendor material consulted.

use crate::geo2d::Point2;

use super::face::GenError;
use super::vcarve_axis::{Outline, Piece, Sample};

/// The first split of an edge, mm.
const STEP: f64 = 0.5;
/// The first split of a corner fan, radians (5 degrees).
const FAN_STEP: f64 = 0.087_266_462_599_716_47;
/// The deepest halving of one first-split interval.
const MAX_HALVINGS: u32 = 12;
/// A straight move may leave the true locus by this much, mm.
pub(super) const CHORD_TOL: f64 = 0.005;
/// The stock the cone leaves on the walls, mm: it covers the chord
/// error of the centre and of the radius together.
pub(super) const ALLOW: f64 = 2.0 * CHORD_TOL;
/// A corner that turns less than this is a chord joint of a curve, not
/// a corner of the drawing (20 degrees): the tip does not run into it.
const MIN_CORNER: f64 = 0.349_065_850_398_865_9;
/// The edge tests one V-carve may spend before it is refused.
const MAX_WORK: u64 = 4_000_000_000;

/// One tool position: the tip's XY and the radius of the cone's circle
/// in the top plane, before the wall allowance.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pt {
    pub(super) c: Point2,
    pub(super) rho: f64,
}

/// What one level keeps of the walk.
#[derive(Clone, Copy)]
pub(super) struct Keep {
    /// The radius of the cone's circle at this level's depth.
    pub(super) cap_r: f64,
    /// A place whose inscribed radius is at or under this was cut to
    /// its final depth by an earlier level.
    pub(super) done_r: f64,
}

impl Keep {
    fn keeps(&self, s: &Sample) -> bool {
        if !s.r.is_finite() || s.r <= self.done_r {
            return false;
        }
        // On the wall of a wide region the cone stands a full radius
        // off the wall: no branch of the axis is ridden. Elsewhere a
        // branch into a nearly straight corner is not ridden.
        s.r >= self.cap_r || s.sep >= MIN_CORNER
    }

    fn pt(&self, s: &Sample) -> Pt {
        let rho = s.r.min(self.cap_r);
        Pt { c: s.centre(rho), rho }
    }
}

/// The kept tool positions of one loop, in walk order, with `None`
/// where the walk dropped a stretch.
pub(super) fn walk_loop(outline: &Outline, pieces: &[Piece], keep: &Keep) -> Result<Vec<Option<Pt>>, GenError> {
    let mut out: Vec<Option<Pt>> = Vec::new();
    for &piece in pieces {
        let span = outline.span(piece);
        let n = match piece {
            // An even count: the middle of each edge is a sample, where
            // a regular polygon's inscribed circle touches every edge.
            Piece::Edge(_) => (2.0 * (span / (2.0 * STEP)).ceil()).clamp(2.0, 4096.0),
            Piece::Fan(_) => (span / FAN_STEP).ceil().clamp(1.0, 72.0),
        } as usize;
        let mut a = outline.eval(piece, 0.0);
        emit(&mut out, keep, &a);
        for i in 0..n {
            let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            let b = outline.eval(piece, t1);
            refine(outline, piece, keep, (t0, &a), (t1, &b), MAX_HALVINGS, &mut out);
            a = b;
        }
        if outline.work.get() > MAX_WORK {
            return Err(GenError::Invalid(
                "V-carve region has too much detail to carve in one operation; carve fewer shapes at a time".into(),
            ));
        }
    }
    Ok(thin(out))
}

/// Drop each position that lies on the straight move between its
/// neighbours: a straight wall is one move, not one move for each
/// sample. The centre and the radius must both be on the line.
fn thin(walk: Vec<Option<Pt>>) -> Vec<Option<Pt>> {
    let tol = 0.1 * CHORD_TOL;
    let on_line = |a: &Pt, m: &Pt, b: &Pt| {
        let d = (b.c.x - a.c.x, b.c.y - a.c.y, b.rho - a.rho);
        let w = (m.c.x - a.c.x, m.c.y - a.c.y, m.rho - a.rho);
        let dd = d.0 * d.0 + d.1 * d.1 + d.2 * d.2;
        if dd <= 0.0 {
            return false;
        }
        let t = (w.0 * d.0 + w.1 * d.1 + w.2 * d.2) / dd;
        let e = (w.0 - t * d.0, w.1 - t * d.1, w.2 - t * d.2);
        (0.0..=1.0).contains(&t) && (e.0 * e.0 + e.1 * e.1 + e.2 * e.2).sqrt() <= tol
    };
    let mut out: Vec<Option<Pt>> = Vec::with_capacity(walk.len());
    // The positions dropped since the last kept one: each must stay on
    // the line to the next candidate.
    let mut dropped: Vec<Pt> = Vec::new();
    for next in walk {
        if let (Some(b), [.., Some(a), Some(m)]) = (&next, out.as_slice())
            && on_line(a, m, b)
            && dropped.iter().all(|q| on_line(a, q, b))
        {
            dropped.push(*m);
            out.pop();
            out.push(next);
            continue;
        }
        dropped.clear();
        out.push(next);
    }
    out
}

fn emit(out: &mut Vec<Option<Pt>>, keep: &Keep, s: &Sample) {
    let next = keep.keeps(s).then(|| keep.pt(s));
    match (out.last(), &next) {
        (Some(None), None) => {}
        (Some(Some(last)), Some(pt)) if same(last, pt) => {}
        _ => out.push(next),
    }
}

pub(super) fn same(a: &Pt, b: &Pt) -> bool {
    (a.c.x - b.c.x).hypot(a.c.y - b.c.y) + (a.rho - b.rho).abs() <= 0.25 * CHORD_TOL
}

/// Emit the samples after `a` up to and including `b`.
fn refine(
    outline: &Outline,
    piece: Piece,
    keep: &Keep,
    a: (f64, &Sample),
    b: (f64, &Sample),
    halvings: u32,
    out: &mut Vec<Option<Pt>>,
) {
    let (ka, kb) = (keep.keeps(a.1), keep.keeps(b.1));
    if halvings == 0 || (!ka && !kb && halvings < MAX_HALVINGS) {
        emit(out, keep, b.1);
        return;
    }
    let tm = 0.5 * (a.0 + b.0);
    let m = outline.eval(piece, tm);
    let km = keep.keeps(&m);
    if ka && kb && km {
        let (pa, pm, pb) = (keep.pt(a.1), keep.pt(&m), keep.pt(b.1));
        let ex = pm.c.x - 0.5 * (pa.c.x + pb.c.x);
        let ey = pm.c.y - 0.5 * (pa.c.y + pb.c.y);
        let er = pm.rho - 0.5 * (pa.rho + pb.rho);
        if ex.hypot(ey) + er.abs() <= CHORD_TOL {
            emit(out, keep, b.1);
            return;
        }
    } else if !ka && !kb && !km {
        emit(out, keep, b.1);
        return;
    }
    refine(outline, piece, keep, a, (tm, &m), halvings - 1, out);
    refine(outline, piece, keep, (tm, &m), b, halvings - 1, out);
}

/// May the tip feed straight from `a` to `b`? Every point along the move
/// where the cone's circle exceeds `ALLOW` must lie inside `region` and
/// keep `outline.dist(c) >= rho - 0.75 * ALLOW`, certified across the whole
/// interval by exact per-edge convexity check with no subdivision (#9261).
pub(super) fn link_ok(outline: &Outline, region: &crate::geo2d::Region, a: &Pt, b: &Pt) -> bool {
    let (dx, dy, dr) = (b.c.x - a.c.x, b.c.y - a.c.y, b.rho - a.rho);
    let len = dx.hypot(dy);
    if !len.is_finite() || !dr.is_finite() {
        return false;
    }
    if a.rho <= ALLOW && b.rho <= ALLOW {
        return true;
    }
    // Restrict to the linear sub-interval where `rho(t) >= ALLOW`: at or
    // under `ALLOW` the tip runs out to Top and cuts nothing.
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    if a.rho < ALLOW {
        t0 = ((ALLOW - a.rho) / dr).clamp(0.0, 1.0);
    } else if b.rho < ALLOW {
        t1 = ((ALLOW - a.rho) / dr).clamp(0.0, 1.0);
    }
    let spare = 0.75 * ALLOW;
    let point = |t: f64| Point2::new(a.c.x + t * dx, a.c.y + t * dy);
    let need_at = |t: f64| a.rho + t * dr - spare;
    for t in [t0, t1] {
        let c = point(t);
        if !region.contains(c) || outline.dist(c) < need_at(t) {
            return false;
        }
    }
    if len == 0.0 {
        return true;
    }
    // Because `need(t) >= 0.25 * ALLOW > 0` everywhere on `[t0, t1]`,
    // `outline.dist(c(t)) >= need(t)` together with `c(t0) in region`
    // proves the whole sub-segment stays strictly inside `region`.
    outline.link_clears(a.c, (dx, dy, len), (t0, t1), (a.rho, dr, spare))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::{Loop, Region};
    use crate::machining2d::vcarve::{VCarveParams, v_carve};
    use crate::machining2d::vcarve_axis::Outline;

    fn issue_9261_region() -> Region {
        let outer = Loop::new(
            [
                (0.9309, -1.7905), (2.3301, -1.3810), (1.9419, -0.6020), (3.1686, 0.6863),
                (2.0037, 1.4143), (1.8094, 3.3105), (-0.3465, 2.1337), (-1.6803, 2.5670),
                (-1.7851, 1.3106), (-2.6675, 0.5998), (-2.4925, -0.4005), (-2.5611, -1.9639),
                (-0.8305, -1.6248), (0.0015, -2.8661),
            ]
            .into_iter()
            .map(|(x, y)| Point2::new(x, y))
            .collect(),
        )
        .expect("outer loop");
        let island = Loop::new(
            [(-0.0095, 0.3090), (0.3557, 0.1510), (-0.3205, -0.7032)]
                .into_iter()
                .map(|(x, y)| Point2::new(x, y))
                .collect(),
        )
        .expect("island loop");
        Region::new(vec![outer, island]).expect("region")
    }

    #[test]
    fn link_ok_rejects_sharp_corner_crossing_and_v_carve_keeps_flank_inside() {
        let region = issue_9261_region();
        let outline = Outline::new(&region).expect("outline");
        let tan_half = 10.0_f64.to_radians().tan();
        let a = Pt { c: Point2::new(2.3301, -1.3810), rho: 0.0 };
        let b = Pt { c: Point2::new(-0.5655, -1.1695), rho: (10.0 - 7.0693) * tan_half + ALLOW };
        assert!(!link_ok(&outline, &region, &a, &b), "direct move past island corner must be rejected");
        // Vertical move inside region passes.
        let v_a = Pt { c: Point2::new(1.0, 0.0), rho: 0.05 };
        let v_b = Pt { c: Point2::new(1.0, 0.0), rho: 0.10 };
        assert!(link_ok(&outline, &region, &v_a, &v_b));

        let params = VCarveParams {
            angle_deg: 20.0,
            tool_diameter: 6.0,
            clearance_z: 15.0,
            retract_z: Some(12.0),
            top_z: 10.0,
            bottom_z: 0.0,
            stepdown: 20.0,
            feed: 800.0,
            plunge_feed: 200.0,
            flat_clear: false,
            flat_stepover: 0.0,
        };
        let path = v_carve(&region, &params).expect("v_carve");
        for mv in &path.moves {
            if mv.kind != crate::cl::MoveKind::Feed {
                continue;
            }
            let len = (mv.to.x - mv.from.x).hypot(mv.to.y - mv.from.y);
            let n = ((len / 0.005).ceil() as usize).max(1);
            for i in 0..=n {
                let t = i as f64 / n as f64;
                let z = mv.from.z + t * (mv.to.z - mv.from.z);
                if z >= params.top_z {
                    continue;
                }
                let cone_r = (params.top_z - z) * tan_half;
                let c = Point2::new(mv.from.x + t * (mv.to.x - mv.from.x), mv.from.y + t * (mv.to.y - mv.from.y));
                let d = outline.dist(c);
                assert!(
                    region.contains(c) && d >= cone_r - 1e-6,
                    "move {:?} -> {:?} at t={t:.4}: d={d:.6}, cone_r={cone_r:.6}",
                    mv.from, mv.to
                );
            }
        }
    }

    fn rect_region(w: f64, h: f64) -> Region {
        let outer = Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(w, 0.0),
            Point2::new(w, h),
            Point2::new(0.0, h),
        ])
        .expect("rect loop");
        Region::new(vec![outer]).expect("rect region")
    }

    fn feed_xy_length(path: &crate::cl::Toolpath) -> f64 {
        path.moves
            .iter()
            .filter(|m| m.kind == crate::cl::MoveKind::Feed)
            .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
            .sum()
    }

    /// #9261: long straight walls (past the old 61.44 mm bisection budget)
    /// must remain accepted by `link_ok` and fully fed by `v_carve`.
    #[test]
    fn link_ok_and_v_carve_keep_long_straight_walls() {
        let rect = rect_region(220.0, 100.0);
        let outline = Outline::new(&rect).expect("outline");
        for len in [61.4, 62.0, 200.0] {
            let a = Pt { c: Point2::new(5.0, 3.0), rho: 3.0 };
            let b = Pt { c: Point2::new(5.0 + len, 3.0), rho: 3.0 };
            assert!(link_ok(&outline, &rect, &a, &b), "wall move of {len} mm must pass");
        }
        let work_before = outline.work.get();
        let a = Pt { c: Point2::new(5.0, 3.0), rho: 3.0 };
        let b = Pt { c: Point2::new(205.0, 3.0), rho: 3.0 };
        assert!(link_ok(&outline, &rect, &a, &b));
        assert!(outline.work.get() - work_before <= 16, "single edge pass, no split storm");

        let params = VCarveParams {
            angle_deg: 90.0,
            tool_diameter: 12.0,
            clearance_z: 15.0,
            retract_z: Some(12.0),
            top_z: 10.0,
            bottom_z: 7.0,
            stepdown: 20.0,
            feed: 800.0,
            plunge_feed: 200.0,
            flat_clear: false,
            flat_stepover: 0.0,
        };
        let slot = v_carve(&rect_region(100.0, 4.0), &params).expect("slot 100x4");
        let slot_len = feed_xy_length(&slot);
        assert!(slot_len > 190.0, "slot 100x4 feed length {slot_len:.2} mm dropped walls");

        let big = v_carve(&rect_region(200.0, 100.0), &params).expect("rect 200x100");
        let big_len = feed_xy_length(&big);
        assert!(big_len > 550.0, "rect 200x100 feed length {big_len:.2} mm dropped walls");
    }
}
