//! The tool solids themselves: one pose's distance, read in the
//! solid's own half-plane, plus the small vector arithmetic the sweep
//! walks need. Split from `field_cut.rs` by the 400-line law - the
//! layer, the window, and the move vocabulary live there; the
//! geometry that says "how far is this point from a tool standing
//! here" lives here.
//!
//! Provenance: point-to-primitive distances from the published
//! catalogue (segment, box-orthant, and the revolved profile read as
//! a planar polygon; the bull nose's rounded rectangle in
//! `field_bull`), and the solids of RS-274 world machining
//! this codebase's dexel atoms already sweep. Nothing from vendor
//! binaries.
//!
//! ## The law here
//!
//! - **The half-plane is exact, both signs.** A solid of revolution
//!   about the axis puts its nearest surface point to any query in
//!   the query's own half-plane: rotating the pair to a common plane
//!   preserves distances and lands the foot on the profile, so the
//!   2-D profile distance IS the 3-D distance. For the cone's inside
//!   values the flank line's perpendicular may under-read near the
//!   axis (its foot can slide off the truncated segment), which can
//!   only SHRINK the claimed removal: the conservative direction,
//!   chosen not born.

use super::field_cut::SdfTool;
use super::kernel::StockError;

use crate::geometry::Point3;

/// Which tool, pre-validated.
pub(crate) enum ToolKind {
    Ball(f64),
    Shanked { r: f64, shank: f64 },
    Flat { r: f64, flank: f64 },
    Taper { r: f64, cot: f64 },
    Drill { r: f64, cot: f64, flank: f64 },
    Bull { r: f64, corner: f64, flank: f64 },
    /// The dovetail head (#1444, #4004), widest at `corner` above tip.
    Dove { r: f64, cot: f64, corner: f64, flank: f64 },
    /// The turning tool's footprint (M13.1 owed; the blade's, #21):
    /// the annular-sector sweep about the lathe axis, `field_cut`'s
    /// `Sweep::Lathe`.
    Lathe { foot: super::field_blade::Footprint, axis: super::field_lathe::LatheAxis },
}

/// The tool's parameters, refused by name when nonsense.
pub(crate) fn tool_kind(tool: &SdfTool) -> Result<ToolKind, StockError> {
    let radius = |r: &f64| -> Result<(), StockError> {
        if !r.is_finite() || *r <= 0.0 {
            return Err(StockError::Invalid(format!(
                "field subtract: tool radius {r} is not a positive finite number"
            )));
        }
        Ok(())
    };
    let length = |what: &str, v: &f64| -> Result<(), StockError> {
        if !v.is_finite() || *v <= 0.0 {
            return Err(StockError::Invalid(format!(
                "field subtract: {what} {v} is not a positive finite number"
            )));
        }
        Ok(())
    };
    Ok(match tool {
        SdfTool::Ball { r } => {
            radius(r)?;
            ToolKind::Ball(*r)
        }
        SdfTool::Shanked { r, shank } => {
            radius(r)?;
            length("shank length", shank)?;
            ToolKind::Shanked { r: *r, shank: *shank }
        }
        SdfTool::Flat { r, flank } => {
            radius(r)?;
            length("flank length", flank)?;
            ToolKind::Flat { r: *r, flank: *flank }
        }
        SdfTool::Taper { r, cot } => {
            radius(r)?;
            length("cone slope", cot)?;
            ToolKind::Taper { r: *r, cot: *cot }
        }
        SdfTool::Drill { r, cot, flank } => {
            radius(r)?;
            length("cone slope", cot)?;
            length("flank length", flank)?;
            ToolKind::Drill { r: *r, cot: *cot, flank: (*flank).max(*r * *cot) }
        }
        SdfTool::BullNose { r, corner, flank } => {
            radius(r)?;
            length("corner radius", corner)?;
            length("flank length", flank)?;
            if flank < corner {
                return Err(StockError::Invalid(format!(
                    "field subtract: rounded corner {corner} must not exceed the flank {flank}"
                )));
            }
            ToolKind::Bull { r: *r, corner: *corner, flank: *flank }
        }
        SdfTool::Dovetail { r, cot, corner, flank } => {
            radius(r)?;
            length("dovetail flank slope", cot)?;
            length("flank length", flank)?;
            if !corner.is_finite() || *corner < 0.0 || *corner > *r {
                return Err(StockError::Invalid(format!(
                    "field subtract: dovetail corner radius {corner} must be in [0, {r}]"
                )));
            }
            let h = 1.0_f64.hypot(*cot);
            let arc_top = *corner * (1.0 + *cot / h);
            if *corner > 0.0 && arc_top > *flank + 1e-9 {
                return Err(StockError::Invalid(format!(
                    "field subtract: dovetail corner {corner} reaches {arc_top} past flank {flank}"
                )));
            }
            let top = if *corner > 0.0 {
                *r - *corner + *corner * (h + *cot) - *flank * *cot
            } else {
                *r - *flank * *cot
            };
            if !arc_top.is_finite() || !top.is_finite() {
                return Err(StockError::Invalid(format!(
                    "field subtract: a dovetail of radius {r}, slope {cot}, corner {corner} has a non-finite profile"
                )));
            }
            if top <= 0.0 {
                return Err(StockError::Invalid(format!(
                    "field subtract: a dovetail of radius {r} narrows to nothing within its flank {flank} (slope {cot})"
                )));
            }
            ToolKind::Dove { r: *r, cot: *cot, corner: *corner, flank: *flank }
        }
        SdfTool::Lathe { profile, axis } => {
            let foot = profile.footprint()?;
            // Re-stated through the gate: a hand-built axis is
            // refused by name, never cut as a NaN spindle.
            let axis = super::field_lathe::LatheAxis::new(axis.origin(), axis.dir())?;
            ToolKind::Lathe { foot, axis }
        }
    })
}

/// The distance from `q` to the parallelogram `o + s e1 + t e2`,
/// `s, t` in [0, 1] (the shanked ball's swept core): the plane's
/// perpendicular where the foot lands inside, else the nearest of the
/// four edges - exact both ways; a degenerate (parallel-sided) one is
/// its edges alone.
pub(crate) fn dist_pt_para(q: Point3, o: Point3, e1: Vec3, e2: Vec3) -> f64 {
    let n = cross(e1, e2);
    let nn = dot(n, n);
    let w = sub(q, o);
    if nn > 1e-24 * (dot(e1, e1) * dot(e2, e2)) && nn > 0.0 {
        let s = dot(cross(w, e2), n) / nn;
        let t = dot(cross(e1, w), n) / nn;
        if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
            return dot(w, n).abs() / nn.sqrt();
        }
    }
    let seg = |a: Point3, d: Vec3| {
        let dd = dot(d, d);
        let v = sub(q, a);
        let t = if dd > 0.0 { (dot(v, d) / dd).clamp(0.0, 1.0) } else { 0.0 };
        let r = sub(q, add(a, scale(d, t)));
        dot(r, r).sqrt()
    };
    let (o1, o2) = (add(o, e1), add(o, e2));
    seg(o, e1).min(seg(o, e2)).min(seg(o1, e2)).min(seg(o2, e1))
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The exact minimizer of `t -> pose_dist` for an upright flat tool
/// on the two moves 2.5-D paths are made of (M7.3's per-cell cost):
/// on a level move `zl` is fixed and the distance only grows with the
/// radial offset, so the minimum sits at the XY foot of the path; on
/// a plunge `rho` is fixed and the box distance is convex in `zl`
/// with its minimum at mid-flank. `None` sends every other move to
/// the golden section.
pub(crate) fn upright_flat_foot(ax: [f64; 3], a: Point3, d: [f64; 3], q: Point3, kind: &RevKind) -> Option<f64> {
    let RevKind::Flat { flank, .. } = kind else {
        return None;
    };
    if ax != [0.0, 0.0, 1.0] {
        return None;
    }
    if d[2] == 0.0 {
        let dd = d[0] * d[0] + d[1] * d[1];
        let t = ((q.x - a.x) * d[0] + (q.y - a.y) * d[1]) / dd;
        return t.is_finite().then(|| t.clamp(0.0, 1.0));
    }
    if d[0] == 0.0 && d[1] == 0.0 {
        let t = (q.z - a.z - 0.5 * flank) / d[2];
        return t.is_finite().then(|| t.clamp(0.0, 1.0));
    }
    None
}

/// The revolved profiles, in their own frame: radius, and the
/// along-axis extent from the tip anchor.
pub(crate) enum RevKind {
    /// cylinder: radius `r`, from 0 to `flank` along the axis
    Flat { r: f64, flank: f64 },
    /// truncated cone: apex at the anchor, up to radius `r`
    Taper { r: f64, cot: f64 },
    /// twist drill (#2441): cone up to `r * cot`, then cylinder of `r` up to `flank`
    Drill { r: f64, cot: f64, flank: f64 },
    /// bull nose (M13.1): cylinder of `r` to `flank`, its bottom edge
    /// rounded by `corner` (`field_bull`'s profile)
    Bull { r: f64, corner: f64, flank: f64 },
    /// dovetail head (#1444, #4004): widest radius `r` at `corner` above
    /// the anchor, narrowing by `cot` per unit height up to `flank`
    Dove { r: f64, cot: f64, corner: f64, flank: f64 },
}

/// The distance from `q` to the tool solid sitting at anchor `t` with
/// axis `ax`: the profile read in the solid's own (rho, along-axis)
/// half-plane (the law this module's header states).
/// A search asks this thousands of times, so each arm calls `hypot` only
/// where its value needs it; the value is the plain formula's, bit for bit.
#[inline]
pub(crate) fn pose_dist(ax: [f64; 3], t: Point3, q: Point3, kind: &RevKind) -> f64 {
    let y = sub(q, t);
    let zl = dot(y, ax);
    let rho = (dot(y, y) - zl * zl).max(0.0).sqrt();
    match kind {
        RevKind::Flat { r, flank } => {
            let most = (rho - r).max(-zl).max(zl - *flank);
            if most > 0.0 { box_gap(rho, zl, *r, *flank) } else { most }
        }
        RevKind::Taper { r, cot } => {
            let h = r * cot;
            let g1 = (rho * cot - zl) / (cot * cot + 1.0).sqrt();
            if g1 <= 0.0 && zl <= h {
                -g1.abs().min(h - zl) // inside: nearest face, flank or top
            } else {
                least_hyp([
                    off_seg2(rho, zl, 0.0, 0.0, *r, h), // the flank segment
                    off_seg2(rho, zl, 0.0, h, *r, h),   // the top face
                    (rho, zl - zl.clamp(0.0, h)),       // the axis, revolved to points
                ])
            }
        }
        RevKind::Drill { r, cot, flank } => drill_dist(rho, zl, *r, *cot, *flank),
        RevKind::Bull { r, corner, flank } => {
            // `bull_dist` measures to the corner's arc first; off the arc
            // its outside answer is the box's.
            let out = rho > *r || zl < 0.0 || zl > *flank;
            if out && !(rho > *r - *corner && zl < *corner) {
                return box_gap(rho, zl, *r, *flank);
            }
            super::field_bull::bull_dist(rho, zl, *r, *corner, *flank)
        }
        RevKind::Dove { r, cot, corner, flank } => super::field_dove::dove_dist(rho, zl, *r, *cot, *corner, *flank),
    }
}

/// Exact Euclidean SDF to a twist drill profile: cone from apex `(0, 0)`
/// to `(r, r * cot)`, followed by cylindrical flute of `r` up to `flank`.
fn drill_dist(rho: f64, zl: f64, r: f64, cot: f64, flank: f64) -> f64 {
    let h = r * cot;
    let f = flank.max(h);
    if rho <= r && zl <= f {
        let d_cone = (rho * h - zl * r) / r.hypot(h);
        if d_cone <= 0.0 {
            return d_cone.max(rho - r).max(zl - f);
        }
    }
    let l2 = r * r + h * h;
    let tc = if l2 > 0.0 { ((rho * r + zl * h) / l2).clamp(0.0, 1.0) } else { 0.0 };
    least_hyp([(rho - tc * r, zl - tc * h), ((rho - r).max(0.0), zl - zl.clamp(h, f))])
}

/// The distance to the box `rho <= r, 0 <= zl <= flank` from outside it.
#[inline]
fn box_gap(rho: f64, zl: f64, r: f64, flank: f64) -> f64 {
    hyp(hyp((rho - r).max(0.0), (-zl).max(0.0)), (zl - flank).max(0.0))
}

/// `x.hypot(y)`, which is the other leg's size where one is zero (C's Annex F).
#[inline]
fn hyp(x: f64, y: f64) -> f64 {
    if x == 0.0 || y == 0.0 { x.abs().max(y.abs()) } else { x.hypot(y) }
}

/// The least `hypot` of the pairs, not called for a pair whose square is
/// over the least one by more than rounding (a few 1e-16 of it). A square
/// under `TINY` may have lost its digits: then every pair is called.
#[inline]
fn least_hyp<const N: usize>(offs: [(f64, f64); N]) -> f64 {
    const TINY: f64 = 1e-200;
    let sq = offs.map(|(x, y)| x * x + y * y);
    let least = sq.iter().copied().fold(f64::INFINITY, f64::min);
    let reach = if least > TINY { least * (1.0 + 1e-12) } else { f64::INFINITY };
    let mut best = f64::INFINITY;
    for ((x, y), s) in offs.into_iter().zip(sq) {
        if s <= reach || s.is_nan() {
            best = best.min(hyp(x, y));
        }
    }
    best
}

/// An UPRIGHT flat pose's exact distance `v` (anchor `foot`, axis +Z)
/// with its ties settled the column engine's way (M7.3): a point ON
/// the flank (`rho == r`) strictly above the floor is removed - the
/// column's reach law is inclusive of its disc - while a point ON the
/// floor is not (the column's top IS the floor: steel to that plane).
/// Elsewhere the old conservative hair stays: outside reads a
/// rounding-scale more than exact, so no other tie ever claims.
pub(crate) fn flat_tie(foot: Point3, q: Point3, kind: &RevKind, v: f64) -> f64 {
    if let RevKind::Flat { r, flank } = kind {
        let zl = q.z - foot.z;
        let rho = (q.x - foot.x).hypot(q.y - foot.y);
        if rho <= *r && zl > 0.0 && zl < *flank {
            return v.min(-f64::MIN_POSITIVE);
        }
    }
    v + 1e-12 + 1e-15 * v.abs()
}

/// Distance in the (rho, z) half-plane from a point to a segment.
pub(crate) fn dist_pt_seg2(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let (x, y) = off_seg2(px, py, ax, ay, bx, by);
    x.hypot(y)
}

/// The offset from a segment's nearest point to the point `p`.
#[inline]
fn off_seg2(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> (f64, f64) {
    let (dx, dy) = (bx - ax, by - ay);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 {
        (((px - ax) * dx + (py - ay) * dy) / dd).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (px - (ax + dx * t), py - (ay + dy * t))
}

pub(crate) type Vec3 = [f64; 3];

pub(crate) fn sub(a: Point3, b: Point3) -> Vec3 {
    [a.x - b.x, a.y - b.y, a.z - b.z]
}

pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn add(p: Point3, v: Vec3) -> Point3 {
    Point3::new(p.x + v[0], p.y + v[1], p.z + v[2])
}

pub(crate) fn scale(v: Vec3, s: f64) -> Vec3 {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[cfg(test)]
#[path = "field_solid_tests.rs"]
mod tests;
