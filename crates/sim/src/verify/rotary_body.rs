//! The flute of a rotary cut less its budget, as ONE convex body (#8165):
//! the points that stand more than the budget inside the flute. Where it
//! meets the part, the flute is more than the budget deep in the part.
//!
//! - **Ball, bull nose, flat.** The flute is a core cylinder grown by the
//!   corner's radius; less the budget it is the same core grown by that much
//!   less. A corner smaller than the budget leaves a square edge.
//! - **A cone** keeps its slope, its skin moved in by the budget.
//! - The top is not moved in: the shank goes on there.
//!
//! Each body has a *level*: negative inside, convex, and changing by no more
//! than the distance moved. Its slope at a point outside is the normal of a
//! plane that has the whole body on one side.
//!
//! Provenance: elementary geometry of a cylinder, a ball and a cone, worked
//! out here. Our own code.

use super::probe::Cutter;
use super::rotary_geom::{add_s, dot, sub, V3};

/// A facet less than this in the flute does not count, mm: float noise.
pub(super) const TOUCH: f64 = 1e-6;

/// The flute less the budget, in the tool's frame (z up the axis from the tip).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Body {
    /// A core cylinder of radius `f` from `zc` up, grown by `c`, cut at `top`.
    Round { f: f64, zc: f64, c: f64, top: f64 },
    /// A point cone rho = `k` z with its skin `b` inside it, no wider than `r`.
    Cone { k: f64, b: f64, r: f64, top: f64 },
}

/// How a flute is read against the facets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Read {
    Body(Body),
    /// No wider or no longer than the budget, or by a hair only: its axis is
    /// read by the distance from the skin.
    Thin,
    /// A shape that this read has no body for.
    Unknown,
}

/// The read of the cutter's flute less `b`.
pub(super) fn read(cu: &Cutter, b: f64) -> Read {
    let r = cu.radius;
    if cu.undercut.is_some() || cu.outline.is_some() || cu.pilot.is_some() {
        return Read::Unknown;
    }
    // Less than this is no body that one point inside it can speak for.
    let hair = 2.0 * TOUCH;
    if r <= b + hair {
        return Read::Thin;
    }
    let body = shape(cu, b);
    let (low, top) = body.heights();
    if top <= low + hair { Read::Thin } else { Read::Body(body) }
}

fn shape(cu: &Cutter, b: f64) -> Body {
    let (r, top) = (cu.radius, cu.flute_len);
    if cu.tip_angle > 0.0 && cu.tip_angle < 180.0 {
        let k = (cu.tip_angle.to_radians() * 0.5).tan();
        return Body::Cone { k, b, r: r - b, top };
    }
    let cr = if cu.corner_r.is_finite() { cu.corner_r.clamp(0.0, r) } else { 0.0 };
    let (f, zc, c) = if cr > b { (r - cr, cr, cr - b) } else { (r - b, b, 0.0) };
    Body::Round { f, zc, c, top }
}

impl Body {
    /// The height of the lowest point, and of the top.
    pub(super) fn heights(&self) -> (f64, f64) {
        match *self {
            Body::Round { zc, c, top, .. } => (zc - c, top),
            Body::Cone { k, b, top, .. } => (b * 1f64.hypot(k) / k, top),
        }
    }

    /// The heights between which its points are nearest to its axis.
    pub(super) fn core(&self) -> (f64, f64) {
        match *self {
            Body::Round { zc, top, .. } => (zc.min(top), top),
            Body::Cone { .. } => self.heights(),
        }
    }

    /// The same body cut off at `z`; `None` when nothing is left of it.
    pub(super) fn cut(mut self, z: f64) -> Option<Self> {
        let (Body::Round { top, .. } | Body::Cone { top, .. }) = &mut self;
        *top = top.min(z);
        let (low, top) = self.heights();
        (top > low).then_some(self)
    }

    /// The points of the body at a level of -`by` or less; `None` when there
    /// is none.
    pub(super) fn inset(self, by: f64) -> Option<Self> {
        let (wide, inner) = match self {
            Body::Round { f, zc, c, top } => {
                // The corner takes what it can, the core the rest.
                let (c, d) = if c >= by { (c - by, 0.0) } else { (0.0, by - c) };
                (f - d, Body::Round { f: f - d, zc: zc + d, c, top: top - by })
            }
            Body::Cone { k, b, r, top } => (r - by, Body::Cone { k, b: b + by, r: r - by, top: top - by }),
        };
        let (low, top) = inner.heights();
        (wide >= 0.0 && top > low).then_some(inner)
    }

    /// The level at (`rho` out, `z` up), and its slope as (out, up).
    fn level(&self, rho: f64, z: f64) -> (f64, f64, f64) {
        let (side, top) = match *self {
            Body::Round { f, zc, c, top } => {
                let (dr, dz) = (rho - f, zc - z);
                let side = if dr > 0.0 && dz > 0.0 {
                    let l = dr.hypot(dz);
                    (l - c, dr / l, -dz / l)
                } else if dr >= dz {
                    (dr - c, 1.0, 0.0)
                } else {
                    (dz - c, 0.0, -1.0)
                };
                (side, top)
            }
            Body::Cone { k, b, r, top } => {
                let l = 1f64.hypot(k);
                let flank = (rho - k * z) / l + b;
                (if flank >= rho - r { (flank, 1.0 / l, -k / l) } else { (rho - r, 1.0, 0.0) }, top)
            }
        };
        if z - top > side.0 { (z - top, 0.0, 1.0) } else { side }
    }

    /// The point farthest along (`dr` out, `dz` up), dr >= 0, as (rho, z).
    fn far(&self, dr: f64, dz: f64) -> (f64, f64) {
        match *self {
            Body::Round { f, zc, c, top } => {
                let rim = (f + if top >= zc { c } else { (c * c - (zc - top).powi(2)).max(0.0).sqrt() }, top);
                let z = zc + c * dz;
                if dz >= 0.0 || z > top { rim } else { (f + c * dr, z) }
            }
            Body::Cone { k, b, r, top } => {
                let h = b * 1f64.hypot(k);
                let at = |z: f64| ((k * z - h).clamp(0.0, r), z);
                let along = |p: &(f64, f64)| p.0 * dr + p.1 * dz;
                [at((h / k).min(top)), at(((r + h) / k).min(top))].into_iter().fold(at(top), |a, p| if along(&p) > along(&a) { p } else { a })
            }
        }
    }
}

/// Where a tool stands: its tip and its unit axis.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    pub(super) tip: V3,
    pub(super) a: V3,
}

impl Pose {
    /// The point `z` up the tool's axis.
    pub(super) fn up(&self, z: f64) -> V3 {
        add_s(self.tip, self.a, z)
    }

    /// The level of `body` at `q`, and its slope there.
    pub(super) fn level(&self, body: &Body, q: V3) -> (f64, V3) {
        let w = sub(q, self.tip);
        let z = dot(w, self.a);
        let p = add_s(w, self.a, -z);
        let rho = dot(p, p).sqrt();
        let (l, out, up) = body.level(rho, z);
        let g = self.a.map(|x| x * up);
        // On the axis no way out is the one; straight down has the body
        // behind it wherever the slope has a part along the axis.
        if rho > 1e-12 {
            (l, add_s(g, p, out / rho))
        } else {
            (l, if up == 0.0 { g } else { self.a.map(|x| x * up.signum()) })
        }
    }

    /// The point of `body` farthest along `d`.
    pub(super) fn far(&self, body: &Body, d: V3) -> V3 {
        let dz = dot(d, self.a);
        let p = add_s(d, self.a, -dz);
        let l = dot(p, p).sqrt();
        let (rho, z) = body.far(l, dz);
        if l > 1e-12 { add_s(self.up(z), p, rho / l) } else { self.up(z) }
    }
}
