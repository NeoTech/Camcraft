//! A form mill's outline as the column engine reads it (#3371, the
//! second slice): a roundover, cove, ogee or hand-drawn router bit as
//! the lowest steel over each distance from the axis.
//!
//! Provenance: the tool meridian of `camcraft_tools::meridian` (#3367:
//! chord and tangent splits of an arc, elementary plane geometry) and
//! the router bit forms of public tool catalogues. Our own design; no
//! vendor source or file consulted.
//!
//! ## The law here
//!
//! - **The radius never narrows upward** (#3369), so the lowest steel at
//!   distance `d` from the axis, `lift(d)`, is one nondecreasing
//!   function, and the steel above it reaches the sky as on every column
//!   atom. An outline that narrows is refused by name (#896).
//! - **A level move and a plunge are exact.** The lowest steel is then at
//!   the closest approach, or at an end, so `lift` is read in closed
//!   form there, on a concave arc too: no chord, and no gap between the
//!   bounds.
//! - **A climbing move has two bounds on a concave arc.** `lift` is not
//!   convex there, so no search proves its minimum. Each concave arc is
//!   split into convex frusta within [`FORM_SAG`] of it: chords for the
//!   OUTER bound (it holds the real bit, so the gouge verdict hides no
//!   cut), tangents for the INNER bound (it lies in the real bit, so no
//!   later setup counts standing stock as gone). Lines and convex arcs
//!   are exact in both.
//! - **A pilot is steel, and it does not cut.** In the outer bound it
//!   removes the columns it goes through, as a counterbore's pilot does
//!   (#4990): a pilot in the part is then seen as a gouge. The inner
//!   bound refuses a bit with a pilot by name: what a pilot stands in is
//!   not cut away. The pilot against uncut stock is #3375's check.
//! - **The carried history's side rays keep a cone inside the bit**, as
//!   for a tapered tip: the inner bound. Its upright rays read the
//!   outline.

use std::sync::Arc;

use camcraft_tools::meridian::{AtomShape, Bound, Meridian};

use super::cut::{run, SimOp};
use super::dexel::Dexel;
use super::kernel::StockError;
use crate::cl::Move;

/// How far a bound of a concave arc may stand from the arc, mm: the
/// solid law's own number (`verify::probe_outline::SAG`).
pub const FORM_SAG: f64 = 1e-3;

/// The field engine's refusal of a form mill, said once.
pub const FIELD_FORM_REFUSAL: &str = "the field engine does not cut a form mill yet (#3371); the column engine does";

/// The inner bound's refusal of a pilot, said once.
pub const FORM_PILOT_REFUSAL: &str =
    "a form mill's pilot does not cut, so the stock that it leaves for a later setup is not known yet (#3375)";

/// Float dust on the order of points, mm.
const EPS: f64 = 1e-9;
/// Smallest slope of the inside cone: a flat form's cone is not flat.
const MIN_COT: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// A flat face out to the piece's radius.
    Face,
    /// A cone: the rise for each mm out from the axis.
    Line { cot: f64 },
    /// An arc that bulges away from the axis, below its centre.
    Convex { zc: f64, rc: f64, rad: f64 },
    /// An arc that bulges toward the axis, above its centre.
    Concave { zc: f64, rc: f64, rad: f64 },
}

/// One piece of the outline: a flat face at `z0` out to `r0`, then its
/// shape up to `z1` at `r1`. The bit is the union of its pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FormPiece {
    pub(super) z0: f64,
    z1: f64,
    pub(super) r0: f64,
    pub(super) r1: f64,
    shape: Shape,
}

impl FormPiece {
    fn line((z0, r0): (f64, f64), (z1, r1): (f64, f64)) -> Self {
        let shape = if r1 - r0 > EPS { Shape::Line { cot: (z1 - z0) / (r1 - r0) } } else { Shape::Face };
        Self { z0, z1, r0, r1, shape }
    }

    /// Height of the lowest steel of the piece over the tip at distance
    /// `d` from the axis (`d <= r1`). Nondecreasing in `d`.
    pub(super) fn lift(&self, d: f64) -> f64 {
        if d <= self.r0 {
            return self.z0;
        }
        let side = |rad: f64, e: f64| (rad * rad - e * e).max(0.0).sqrt();
        let z = match self.shape {
            Shape::Face => self.z0,
            Shape::Line { cot } => self.z0 + (d - self.r0) * cot,
            Shape::Convex { zc, rc, rad } => zc - side(rad, d - rc),
            Shape::Concave { zc, rc, rad } => zc + side(rad, rc - d),
        };
        z.clamp(self.z0, self.z1)
    }

    /// Slope of a cone's side; `None` for a flat face and for an arc.
    pub(super) fn slope(&self) -> Option<f64> {
        if let Shape::Line { cot } = self.shape { Some(cot) } else { None }
    }

    /// True for a flat face, whose lowest steel is one height.
    pub(super) fn is_face(&self) -> bool {
        self.shape == Shape::Face
    }
}

/// Add `p` unless an earlier piece already covers it (a straight side
/// over a form that reaches its radius).
fn add(out: &mut Vec<FormPiece>, p: FormPiece) {
    if p.shape != Shape::Face || out.last().is_none_or(|q| q.r1 < p.r1 - EPS) {
        out.push(p);
    }
}

/// A form mill's outline, ready for the column engine.
#[derive(Clone, Debug, PartialEq)]
pub struct FormOutline {
    r: f64,
    exact: Vec<FormPiece>,
    outer: Vec<FormPiece>,
    inner: Vec<FormPiece>,
    /// Slope of the widest cone from the tip inside the inner bound.
    cot: f64,
    pilot: bool,
    feature: f64,
}

impl FormOutline {
    /// The outline of `m` (tip at z 0). Refused by name: an outline that
    /// narrows upward, one with no radius, a needle on the axis, and an
    /// arc that the split refuses.
    pub fn of(m: &Meridian) -> Result<Self, String> {
        let pts = m.points();
        let r = pts.iter().fold(0.0_f64, |r, p| r.max(p.r));
        if r <= EPS {
            return Err("a form outline with no radius cuts nothing".into());
        }
        let mut exact = Vec::new();
        for (i, w) in pts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let narrows = || format!("the form outline narrows upward from point {}: an undercut form is not simulated (#896)", i + 1);
            if b.r < a.r - EPS {
                return Err(narrows());
            }
            if b.z - a.z <= EPS {
                continue; // a flat step: the base face of the piece over it
            }
            let Some((zc, rc, rad)) = m.circle(i) else {
                add(&mut exact, FormPiece::line((a.z, a.r), (b.z, b.r)));
                continue;
            };
            let tol = 1e-7 * rad.max(1.0);
            let convex = a.arc > 0.0;
            if if convex { b.z > zc + tol } else { a.z < zc - tol } {
                return Err(narrows());
            }
            let shape = if convex { Shape::Convex { zc, rc, rad } } else { Shape::Concave { zc, rc, rad } };
            exact.push(FormPiece { z0: a.z, z1: b.z, r0: a.r, r1: b.r, shape });
        }
        let top = pts.last().map_or(0.0, |p| p.z);
        // A flat step at the very top has no piece over it.
        let shoulder = FormPiece::line((top, r), (top, r));
        add(&mut exact, shoulder);
        let split = |bound| -> Result<Vec<FormPiece>, String> {
            let mut out = Vec::new();
            for a in m.atoms(bound, FORM_SAG).map_err(|e| e.to_string())? {
                match a.shape {
                    AtomShape::Frustum { r0, r1 } => add(&mut out, FormPiece::line((a.z0, r0), (a.z1, r1))),
                    AtomShape::Zone { zc, rc, rad } => {
                        out.push(FormPiece { z0: a.z0, z1: a.z1, r0: a.rho(a.z0), r1: a.rho(a.z1), shape: Shape::Convex { zc, rc, rad } });
                    }
                }
            }
            add(&mut out, shoulder);
            Ok(out)
        };
        let (outer, inner) = (split(Bound::Outer)?, split(Bound::Inner)?);
        // The cone inside: as steep as the steepest line from the tip to the
        // lowest steel of the inner outline. On a line and on a convex arc
        // that line is steepest at an end of the radii that the piece adds.
        // The top of a straight side is not lowest steel: a wall adds none.
        let (mut cot, mut within) = (MIN_COT, 0.0_f64);
        for p in &inner {
            for d in [within, p.r1] {
                let z = p.lift(d);
                if z > EPS && d <= EPS {
                    return Err("the form outline climbs along the tool axis with no radius".into());
                }
                if z > EPS {
                    cot = cot.max(z / d);
                }
            }
            within = within.max(p.r1);
        }
        if !cot.is_finite() {
            return Err("the form outline is not finite".into());
        }
        let sizes = pts.iter().flat_map(|p| [p.r, p.arc.abs()]).filter(|v| *v > EPS);
        let feature = sizes.fold(r, f64::min);
        Ok(Self { r, exact, outer, inner, cot, pilot: m.cutting().iter().any(|c| !c), feature })
    }

    /// The widest radius of the bit, mm.
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.r
    }

    /// The smallest radius the outline shows, of an arc or at a corner:
    /// what the cell of the grid must resolve.
    #[must_use]
    pub fn feature(&self) -> f64 {
        self.feature
    }

    /// Slope (cot of the half angle) of the widest cone from the tip that
    /// stays inside the inner bound, so inside the bit. A reader that
    /// credits or carries stock and knows no outline cuts it: it never
    /// counts standing stock as gone. A reader that judges a gouge must
    /// not: the bit cuts more than the cone.
    #[must_use]
    pub fn inside_cone(&self) -> f64 {
        self.cot
    }

    /// True when the bit has a pilot, which does not cut.
    #[must_use]
    pub fn has_pilot(&self) -> bool {
        self.pilot
    }

    /// Height of the lowest steel over the tip at distance `d` from the
    /// axis, exact; `None` past the bit's radius.
    #[must_use]
    pub fn lift(&self, d: f64) -> Option<f64> {
        self.exact.iter().find(|p| d <= p.r1).map(|p| p.lift(d))
    }
}

/// An outline with the bound that a climbing move reads.
#[derive(Clone, Debug)]
pub(super) struct FormCut {
    pub(super) outline: Arc<FormOutline>,
    bound: Bound,
}

impl FormCut {
    /// The cut that a gouge verdict reads: the outer bound.
    pub(super) fn verdict(outline: &Arc<FormOutline>) -> Self {
        Self { outline: Arc::clone(outline), bound: Bound::Outer }
    }

    /// The exact pieces: a level move's.
    pub(super) fn exact(&self) -> &[FormPiece] {
        &self.outline.exact
    }

    /// The convex pieces of the bound: a climbing move's.
    pub(super) fn split(&self) -> &[FormPiece] {
        match self.bound {
            Bound::Outer => &self.outline.outer,
            Bound::Inner => &self.outline.inner,
        }
    }
}

/// Run one form mill's moves (tip positions) through the grid. `bound` is
/// the side of the truth a climbing move errs to: `Outer` for a gouge
/// verdict, `Inner` for stock that a later operation reads. Refused by
/// name before any column is lowered: what [`super::simulate`] refuses,
/// and the inner bound of a bit with a pilot.
pub fn simulate_form(dex: &mut Dexel, moves: &[Move], outline: &Arc<FormOutline>, bound: Bound) -> Result<(), StockError> {
    if bound == Bound::Inner && outline.pilot {
        return Err(StockError::Invalid(FORM_PILOT_REFUSAL.into()));
    }
    let op = SimOp { moves, radius: outline.r, ball: false, cone: Some(outline.cot), corner: None };
    run(dex, &[op], Some(&FormCut { outline: Arc::clone(outline), bound }))
}

#[cfg(test)]
#[path = "form_outline_tests.rs"]
mod tests;
