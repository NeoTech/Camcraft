//! The lead shapes of the rotary pass kinds (#8079): the 90 degree
//! TANGENT ARC and the straight TANGENT LINE, beside the half circle of
//! `rotary_lead`. Every shape lies in the plane of the pass's own
//! tangent `t` and the station radial `n` at the join, and is tangent to
//! the pass there; the tool holds one pose through it.
//!
//! - The tangent arc of radius `r` has its centre `r` off the join, on
//!   the side of the tool axis (where the half circle's centre stands).
//!   The lead-in starts `r` off the pass and `r` back along it, moving
//!   in toward the pass, and turns 90 degrees into the pass; the
//!   lead-out leaves the pass along it and turns out, its mirror.
//! - The tangent line of length `l` is one straight move along `t`: the
//!   lead-in runs from `l` back along the tangent onto the join, the
//!   lead-out from the join to `l` on past it.
//!
//! Neither shape starts over the join, as the half circle's top does:
//! the emitter (`rotary_flow_emit::lead`) moves the tool across on the
//! plunge cylinder to stand over the lead's own end, and the tool then
//! plunges and rises along the join's radial, as the plain plunge does.
//!
//! Provenance: the linear (tangent line) and quarter-arc (tangent arc)
//! leads of 2D contouring - this codebase's own `Lead::Linear` and
//! `Lead::Arc` - set into the plane of the pass tangent and the radial of
//! 4-axis rotary milling from general machining practice. No vendor
//! material consulted.

use crate::geometry::Point3;

use super::{MAX_CHORDS, RotaryLead, add, half_circle, scale, unit};

#[cfg(test)]
#[path = "rotary_lead_shape_tests.rs"]
mod tests;

/// The points of `lead` at the `join` station (`t` the pass's travel
/// there, `axis` the station radial), chorded within `tol`, as
/// [`half_circle`] states them: a lead-in's points end ON `join`, bit
/// for bit, its first point the plunge's end; a lead-out's run from the
/// join (not listed) out. `Err` names why no lead stands.
pub(in crate::multiaxis) fn points(
    lead: RotaryLead,
    join: Point3,
    t: Point3,
    axis: [f64; 3],
    tol: f64,
    into: bool,
) -> Result<Vec<Point3>, String> {
    match lead {
        RotaryLead::None => Err("no lead is set".into()),
        RotaryLead::Tangential { radius } => half_circle(join, t, axis, radius, tol, into),
        RotaryLead::TangentArc { radius } => quarter_arc(join, t, axis, radius, tol, into),
        RotaryLead::TangentLine { length } => line(join, t, length, into),
    }
}

/// The unit travel and the in-plane normal of the travel on the side of
/// the tool axis, as the half circle reads them.
fn frame(t: Point3, axis: [f64; 3]) -> Result<(Point3, Point3), String> {
    let n = Point3::new(axis[0], axis[1], axis[2]);
    let t = unit(t).ok_or("the pass has no travel at its end")?;
    let m = unit(n - scale(t, n.dot(t))).ok_or("the pass runs along the tool axis at its end")?;
    Ok((t, m))
}

fn finite(pts: Vec<Point3>) -> Result<Vec<Point3>, String> {
    if pts.iter().all(|q| q.is_finite()) {
        Ok(pts)
    } else {
        Err("the lead does not read finite".into())
    }
}

/// The 90 degree tangent arc. Lead-in, `phi` 0 to PI/2: from `c - r t`
/// (moving `-m`, in toward the pass) to `c - r m`, the join (moving
/// `+t`). Lead-out, its mirror: from the join (moving `+t`) to `c + r t`
/// (moving `+m`, out).
fn quarter_arc(join: Point3, t: Point3, axis: [f64; 3], r: f64, tol: f64, into: bool) -> Result<Vec<Point3>, String> {
    let (t, m) = frame(t, axis)?;
    if !(r.is_finite() && r > 0.0) {
        return Err(format!("a tangent arc radius of {r} mm does not stand"));
    }
    let tol = tol.clamp(1e-6 * r, r);
    let step = 2.0 * (1.0 - tol / r).clamp(-1.0, 1.0).acos();
    let quarter = std::f64::consts::FRAC_PI_2;
    let chords = if step > 1e-9 { (quarter / step).ceil() as usize } else { MAX_CHORDS };
    let chords = chords.clamp(2, MAX_CHORDS);
    let centre = add(join, scale(m, r));
    let at = |phi: f64| {
        let (s, c) = phi.sin_cos();
        if into {
            add(centre, scale(add(scale(t, c), scale(m, s)), -r))
        } else {
            add(centre, add(scale(t, r * s), scale(m, -r * c)))
        }
    };
    let first = usize::from(!into);
    let mut pts: Vec<Point3> = (first..=chords).map(|j| at(quarter * j as f64 / chords as f64)).collect();
    if into && let Some(last) = pts.last_mut() {
        *last = join;
    }
    finite(pts)
}

/// The straight tangent line of `length` along the travel `t`.
fn line(join: Point3, t: Point3, length: f64, into: bool) -> Result<Vec<Point3>, String> {
    let t = unit(t).ok_or("the pass has no travel at its end")?;
    if !(length.is_finite() && length > 0.0) {
        return Err(format!("a tangent line length of {length} mm does not stand"));
    }
    if into {
        finite(vec![add(join, scale(t, -length)), join])
    } else {
        finite(vec![add(join, scale(t, length))])
    }
}
