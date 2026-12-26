//! The tangential lead of the rotary pass kinds (#6762): the shared
//! lead module. Rotary Flow and Rotary Guided ride it: both kinds'
//! passes are emitted by the same
//! [`Emitter`](super::rotary_flow_emit::Emitter) and take the same
//! [`Leads`](super::rotary_lead_drive::Leads) driver. A driver given
//! the tool ([`Body`]) also reads the whole tool column above each lead
//! (`rotary_lead_column`, #7985).
//!
//! The lead is named like the 2D Contour's `Lead::Tangential` and keeps
//! its radius law: a HALF circle of `radius`, tangent to the pass at the
//! join. The tool comes down to `2 * radius` off the pass start, moves
//! parallel to the pass (backwards), curves over and meets the pass
//! start still moving along it; the lead-out mirrors it at the pass end.
//! The half circle lies in the plane of the pass's own tangent and the
//! station radial at the join (the tool axis there), so it rises off the
//! skin the way the radial plunge does, and the tool holds one pose
//! through it: the rotary axis does not turn during a lead.
//!
//! Every lead is read by the swept-ball law the whole-program proof
//! reads (`rotary_flow_guard::prove_path`: the ball radius less the
//! oracle's float allowance, plus the drift of the pose between the two
//! ends of each chord), and it must stay at or under the hop cylinder.
//! A lead that is not proven is not written: the pass keeps its plunge
//! or its lift, and the caller's notes name the pass and the reason.
//!
//! #8079 adds two shapes a machinist means by "tangent": the 90 degree
//! tangent arc and the straight tangent line (`rotary_lead_shape`). The
//! half circle keeps its stored name `tangential` and its program; the
//! UI calls it "Half circle". Every shape is read by the same proofs.
//!
//! Provenance: the half-circle tangential lead of 2D contouring (this
//! codebase's own `Lead::Tangential`), set into the plane of the pass
//! tangent and the radial of 4-axis rotary milling from general
//! machining practice. No vendor material consulted.

use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::Tool;
use crate::verify::Cutter;

use super::axis::Axis;
use super::rotary_flow_frame::cyl_of;
use super::rotary_flow_guard::seg_clearance;
use super::rotary_flow_guard_sweep::axis_drift;
use super::rotary_lead_column::Column;
use super::rotary_flow_pass::TOUCH;
use super::rotary_flow_unwrap::Basis;

#[cfg(test)]
#[path = "rotary_lead_tests.rs"]
mod tests;

// #8079: the tangent arc and the tangent line.
#[path = "rotary_lead_shape.rs"]
pub(super) mod shape;
// #8079: no point of a tangent arc or line stands past the part's ends.
#[path = "rotary_lead_reach.rs"]
pub(super) mod reach;
// #8079: the workholding law a lead is judged by, the caller's.
#[path = "rotary_lead_judge.rs"]
pub(super) mod judge;

/// The chord cap of one lead half circle.
const MAX_CHORDS: usize = 512;

/// How a rotary pass enters and leaves the cut where a Lift hop joins
/// it: the first pass, the last pass and every pass a Lift hop links.
/// A link that stays in the cut (a spiral seam or ramp) takes no lead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum RotaryLead {
    /// The radial plunge in and the radial lift out - the program every
    /// rotary pass rode before #6762.
    #[default]
    None,
    /// The HALF CIRCLE ("Half circle" in the UI; stored `tangential`): a
    /// half circle of `radius`, mm, tangent to the pass at its start and
    /// at its end (the 2D Contour's tangential lead law): the tool
    /// stands `2 * radius` off the pass where the lead begins.
    Tangential { radius: f64 },
    /// The tangent arc (#8079): a 90 degree arc of `radius`, mm. The
    /// lead-in starts `radius` off the pass and `radius` back along it,
    /// moving in toward the pass, and meets the pass tangentially; the
    /// lead-out is its mirror (`rotary_lead_shape`).
    TangentArc { radius: f64 },
    /// The tangent line (#8079): one straight line of `length`, mm,
    /// along the pass tangent at its start (and its end).
    TangentLine { length: f64 },
}

impl RotaryLead {
    /// The door's read: a radius or a length that is not finite or not
    /// above 0 is refused by name.
    pub fn validate(&self, kind: &str) -> Result<(), GenError> {
        let (what, v) = match *self {
            RotaryLead::None => return Ok(()),
            RotaryLead::Tangential { radius } => ("tangential lead radius", radius),
            RotaryLead::TangentArc { radius } => ("tangent arc lead radius", radius),
            RotaryLead::TangentLine { length } => ("tangent line lead length", length),
        };
        if v.is_finite() && v > 0.0 {
            return Ok(());
        }
        let set = if matches!(self, RotaryLead::TangentLine { .. }) { "a length" } else { "a radius" };
        Err(GenError::Invalid(format!(
            "{kind}: the {what} must be a finite number above 0 mm, not {v} - set {set}, or turn the lead off"
        )))
    }

    /// The door of Rotary Parallel and Rotary Contour (#7479): their
    /// posed lead plans the half circle only, so the tangent arc and the
    /// tangent line are refused there by name; then [`Self::validate`].
    pub fn validate_posed(&self, kind: &str) -> Result<(), GenError> {
        if matches!(self, RotaryLead::TangentArc { .. } | RotaryLead::TangentLine { .. }) {
            return Err(GenError::Invalid(format!(
                "{kind}: the {} lead is planned for Rotary Flow and Rotary Guided only - this \
                 kind writes the half circle lead; pick Half circle, or turn the lead off",
                self.name()
            )));
        }
        self.validate(kind)
    }

    /// The lead's size: the radius of the half circle or the tangent
    /// arc, the length of the tangent line; `None` with the lead off.
    pub fn size(&self) -> Option<f64> {
        match *self {
            RotaryLead::None => None,
            RotaryLead::Tangential { radius } | RotaryLead::TangentArc { radius } => Some(radius),
            RotaryLead::TangentLine { length } => Some(length),
        }
    }

    /// The shape's name in the notes: `tangential` for the half circle,
    /// the words the notes wrote before #8079.
    pub fn name(&self) -> &'static str {
        match self {
            RotaryLead::None => "no",
            RotaryLead::Tangential { .. } => "tangential",
            RotaryLead::TangentArc { .. } => "tangent arc",
            RotaryLead::TangentLine { .. } => "tangent line",
        }
    }
}

pub(super) fn add(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

pub(super) fn scale(a: Point3, s: f64) -> Point3 {
    Point3::new(a.x * s, a.y * s, a.z * s)
}

fn unit(a: Point3) -> Option<Point3> {
    let l = a.dot(a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| scale(a, 1.0 / l))
}

/// The half circle of a lead at the `join` station, chorded within
/// `tol`: `t` is the pass's travel at the join, `axis` the tool axis
/// (the station radial) there. The circle lies in the plane of the two,
/// its centre `radius` off the join on the side of the axis, so it is
/// tangent to the pass at the join and rises `2 * radius` off it.
///
/// `into` (a lead-in) runs from the top, moving against `t`, down to the
/// join, arriving along `t`; the points end ON `join`, bit for bit. A
/// lead-out runs from the join (not listed) up to the top. `Err` names
/// why no circle stands: a travel along the axis, or a degenerate read.
pub(super) fn half_circle(
    join: Point3,
    t: Point3,
    axis: [f64; 3],
    radius: f64,
    tol: f64,
    into: bool,
) -> Result<Vec<Point3>, String> {
    let n = Point3::new(axis[0], axis[1], axis[2]);
    let t = unit(t).ok_or("the pass has no travel at its end")?;
    // The in-plane normal of the travel, on the side of the tool axis.
    let m = unit(n - scale(t, n.dot(t))).ok_or("the pass runs along the tool axis at its end")?;
    let tol = tol.clamp(1e-6 * radius, radius);
    let step = 2.0 * (1.0 - tol / radius).clamp(-1.0, 1.0).acos();
    let chords = if step > 1e-9 { (std::f64::consts::PI / step).ceil() as usize } else { MAX_CHORDS };
    let chords = chords.clamp(4, MAX_CHORDS);
    let centre = add(join, scale(m, radius));
    // Lead-in phi: 0 (top, moving -t) to PI (the join, moving +t);
    // lead-out the mirror: the join, moving +t, to the top.
    let at = |phi: f64| {
        let (s, c) = phi.sin_cos();
        if into {
            add(centre, add(scale(m, radius * c), scale(t, -radius * s)))
        } else {
            add(centre, add(scale(m, -radius * c), scale(t, radius * s)))
        }
    };
    let mut pts: Vec<Point3> = Vec::with_capacity(chords + 1);
    let first = usize::from(!into);
    for j in first..=chords {
        pts.push(at(std::f64::consts::PI * j as f64 / chords as f64));
    }
    if into && let Some(last) = pts.last_mut() {
        *last = join;
    }
    if pts.iter().all(|q| q.is_finite()) {
        Ok(pts)
    } else {
        Err("the lead circle does not read finite".into())
    }
}

/// The lead's fit: every point of the circle stands at or under the hop
/// cylinder (`hop`, a ball-centre radius), or the reason it does not.
pub(super) fn fits(ax: &Axis, basis: &Basis, pts: &[Point3], lead: RotaryLead, hop: f64) -> Result<(), String> {
    let size = lead.size().unwrap_or(0.0);
    for q in pts {
        let (_, _, rho) = cyl_of(ax, basis, *q);
        let Some(rho) = rho else {
            return Err("the lead circle crosses the axis line".into());
        };
        if rho.is_nan() || rho > hop + 1e-9 {
            if !matches!(lead, RotaryLead::Tangential { .. }) {
                return Err(format!(
                    "the {size:.3} mm {} lead rises to R {rho:.3} mm, over the hop cylinder at R {hop:.3} mm - \
                     the lead does not fit under the hop",
                    lead.name()
                ));
            }
            return Err(format!(
                "a {size:.3} mm radius rises to R {rho:.3} mm, over the hop cylinder at R {hop:.3} mm - \
                 the radius does not fit under the hop"
            ));
        }
    }
    Ok(())
}

/// The tool a lead's column reads (#6762 part 2, made gap-free by
/// #7985): the whole stack - ball, flute, shank, holder - as the solid
/// law reads it ([`Cutter::of`]). A stock to leave rides in the tool
/// itself: the leave kernels plan with `rotary_leave::grown`, whose
/// flute, shank and holder are each grown with the ball, and state the
/// leave ([`Body::leaving`]) so each flat foot is read that much lower,
/// as the grown solid's stands (#8018's second review).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::multiaxis) struct Body {
    cutter: Cutter,
    leave: f64,
}

impl Body {
    /// The body of `tool`.
    pub(in crate::multiaxis) fn of(tool: &Tool) -> Body {
        Body { cutter: Cutter::of(tool), leave: 0.0 }
    }

    /// The same body when its tool is the real one grown by the stock to
    /// leave `s` (`rotary_leave::grown`; 0 for none): the radii already
    /// carry `s`, and each flat foot is read `s` under its own.
    pub(in crate::multiaxis) fn leaving(self, s: f64) -> Body {
        Body { leave: s, ..self }
    }

    /// A bare ball of radius `r` with a long flute of its own radius (a
    /// test body).
    #[cfg(test)]
    pub(in crate::multiaxis) fn ball(r: f64) -> Body {
        let g = crate::tools::ToolGeom {
            radius: r,
            nose_radius: 0.0,
            flute_len: 1000.0,
            shank_radius: r,
            shank_len: 0.0,
            holder_radius: r,
            holder_len: 0.0,
        };
        Body { cutter: Cutter { corner_r: r, ..Cutter::flat(&g) }, leave: 0.0 }
    }

    /// #8079 round 4: how far the body stands past its ball centre (ball
    /// radius `r`) along the unit `d` while the tool's axis is the unit
    /// `u`: the ball, then each band's rim (flute, shank, holder) at its
    /// two ends, a band of radius `w` from `a` to `b` over the tip standing
    /// `(t - r) u.d + w |d x u|` along `d` at height `t`.
    pub(in crate::multiaxis) fn ahead(&self, r: f64, u: [f64; 3], d: Point3) -> f64 {
        let c = &self.cutter;
        let a = u[0] * d.x + u[1] * d.y + u[2] * d.z;
        let s = (1.0 - a * a).max(0.0).sqrt();
        let (fl, sh) = (c.flute_len, c.flute_len + c.shank_len);
        let bands = [(0.0, fl, c.radius), (fl, sh, c.shank_radius), (sh, sh + c.holder_len, c.holder_radius)];
        bands.iter().flat_map(|&(lo, hi, w)| [lo, hi].map(|t| (t - r) * a + w * s)).fold(r, f64::max)
    }

    /// The column read of one lead (`rotary_lead_column`): `chain` the
    /// ball centres of radius `r` in the order the tool runs them with
    /// the pose held at each, `hop` the link cylinder's radius (a chain
    /// end that stands farther out counts), the pose blend cut within
    /// `tol`. No facet is excused at the join, as before #7985.
    pub(super) fn read(
        &self,
        (ax, basis): (&Axis, &Basis),
        model: (&[Triangle], &[[f64; 6]]),
        (r, tol): (f64, f64),
        chain: &[(Point3, [f64; 3])],
        hop: f64,
    ) -> Result<(), String> {
        let rho = |q| cyl_of(ax, basis, q).2;
        let hop = chain.iter().filter_map(|&(q, _)| rho(q)).fold(hop, f64::max);
        let col = Column { r, s: 0.0, grown: self.leave, cutter: &self.cutter, tol, model };
        // The notes keep the words the Guided leads wrote before #7985:
        // the ball and the flute are "the tool".
        col.read(&rho, chain, hop, None).map_err(|(what, text)| match what {
            "ball" | "flute" => text.replacen(&format!("the tool's {what}"), "the tool", 1),
            "" => text,
            _ => text.replacen(&format!("the tool's {what}"), &format!("the {what}"), 1),
        })
    }
}

/// The swept-ball read of one lead, the law `prove_path` reads over the
/// posted moves: each step of `chain` (a ball centre and the pose the
/// tool holds there) keeps the ball radius, less the oracle's float
/// allowance, plus the drift of the pose between its ends off every
/// facet.
pub(super) fn prove(model: (&[Triangle], &[[f64; 6]]), r: f64, chain: &[(Point3, [f64; 3])]) -> Result<(), String> {
    for w in chain.windows(2) {
        let ((a, pa), (b, pb)) = (w[0], w[1]);
        let need = r - TOUCH + axis_drift(pa, pb, r);
        let got = seg_clearance(a, b, model.0, model.1, need + 1e-6);
        if got.is_nan() || got < need {
            return Err(format!(
                "its swept ball comes {:.4} mm from the part, inside the {r:.3} mm ball radius - it would gouge",
                got.max(0.0)
            ));
        }
    }
    Ok(())
}
