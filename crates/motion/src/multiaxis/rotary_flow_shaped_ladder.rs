//! Rotary Flow's radial stepdown with a flat end mill or a bull nose
//! (#8246, on #7470 and #7523 slice 2).
//!
//! The ball of the cutter's diameter plans the ladder as it does for a
//! ball tool (`rotary_flow_ladder`): every level the flow pattern held
//! outside its own floor cylinder, the last level the finishing plan. Each
//! level is then SEATED for the real cutter by the seat of
//! [`super::rotary_flow_shaped`], every move between seated points proved
//! by it:
//!
//! - A level held outside a floor is seated against the part AND a prism
//!   that holds the floor cylinder inside it (its faces touch the
//!   cylinder; they stand at most [`SAG`] outside it). So the seat's
//!   proof that no move carries the cutter deeper into that mesh than its
//!   proved depth (0.002 mm at most for the cutter read a tenth of a
//!   micron narrower, so about 0.0021 mm for the real one) is the proof
//!   that the level never cuts under its own floor by more than that - so
//!   never as deep as the level after it, one stepdown lower. The ladder plans such a level on
//!   the station radials, so it is seated under the radial.
//! - The last level is seated against the part under Flow's own pose law
//!   (the flat-face normal where it holds), as the one-level program is.
//! - The joins between levels are the ladder's own indexes on the hop
//!   cylinder; every rapid of the joined program is proved clear of the
//!   part for the real cutter, or refused by name.
//!
//! Provenance: radial stepdown roughing of 4-axis rotary work from
//! general machining practice; the circumscribed polygon of elementary
//! geometry; our own composition on this codebase's seat. No vendor
//! material consulted.

use crate::cl::Toolpath;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::rotary_flow::RotaryFlowParams;
use super::rotary_flow_frame::tool_axis;
use super::rotary_flow_shaped::{ball_of, cut_note, lift_note, refuse, rim_lift, seated, with_seat, KIND};
use super::rotary_ladder::Ladder;
use super::rotary_ladder_field::PriorCut;
use super::rotary_ladder_run::{join, said_once, Levels};
use super::rotary_parallel_shaped_refuse::ShapedOptions;
use super::rotary_shaped_drop::ShapedCutter;
use super::tilt::AxisControl;

/// The most a floor prism's face stands outside its cylinder, mm: what a
/// level may leave over its floor besides the ball's own.
pub const SAG: f64 = 1e-3;
/// The fewest sides of a floor prism.
const MIN_SIDES: f64 = 64.0;
/// The most: a floor past about 6.8 m about the axis is refused.
const MAX_SIDES: f64 = 8192.0;

/// [`super::rotary_flow_ladder_after`] cut with the flat or bull-nose
/// `cut`: the ball's levels, each seated for the real cutter and held
/// over its floor by the proof, joined on the hop cylinder.
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder and the cutter
pub fn rotary_flow_shaped_ladder(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    (l, prior): (&Ladder, &[PriorCut]),
    (cut, o): (&ShapedCutter, ShapedOptions),
) -> Result<Toolpath, GenError> {
    let lv = rotary_flow_shaped_levels(chains, facets, stock, ax, p, c, (l, prior), (cut, o))?;
    let ball = ball_of(cut, p)?;
    let q = RotaryFlowParams { tool: &ball, ..*p };
    let hop = lv.hop;
    let (levels, notes) = said_once(lv);
    let path = join(KIND, ax, &q, (c, None), cut.radius, hop, levels, notes)?;
    finish(path, facets, ax, p, cut)
}

/// The joined ladder made ready to send: every rapid proved clear of the
/// part for the real cutter (the indexes between levels are the ball's),
/// the controller's letters walked, the "cannot be posted" note added.
/// The joins ride the hop cylinder, clear by construction; the proof here
/// is what refuses one that is not.
fn finish(mut path: Toolpath, facets: &[Triangle], ax: &Axis, p: &RotaryFlowParams<'_>, cut: &ShapedCutter) -> Result<Toolpath, GenError> {
    with_seat(facets, ax, p, cut, None, |seat| seat.clear_rapids(&path.moves))?;
    path.moves = super::rotary_flow_letters::walk_letters(KIND, path.moves)?;
    path.notes.push(cut_note(cut));
    Ok(path)
}

/// The levels of [`rotary_flow_shaped_ladder`], each seated, not yet
/// joined: a level held outside a floor is proved never to carry the
/// cutter under it.
#[allow(clippy::too_many_arguments)] // the kernel's own reads, plus the ladder and the cutter
pub fn rotary_flow_shaped_levels(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
    (l, prior): (&Ladder, &[PriorCut]),
    (cut, o): (&ShapedCutter, ShapedOptions),
) -> Result<Levels, GenError> {
    let ball = ball_of(cut, p)?;
    // The stepdown is what this entry cuts; every other option is
    // refused by name as the one-level program refuses it.
    refuse(cut, p, c, &ShapedOptions { stepdown: false, ..o })?;
    let q = RotaryFlowParams { tool: &ball, ..*p };
    let basis = super::rotary_flow_flat::planned_basis(facets, ax, &q, cut.radius, c, true)?;
    // The links clear the stock by the rim too.
    let lift = rim_lift(cut, basis.flats.is_some());
    let mut lv = super::rotary_flow_ladder::levels_raised(chains, facets, stock, ax, &q, c, l, prior, lift)?;
    lv.notes.extend(lift_note(lift));
    lv.notes.extend(foil_note(&lv, basis.flats.is_some()));
    let law = |w: Point3| tool_axis(ax, &basis, w);
    for (floor, path) in &mut lv.cut {
        *path = match *floor {
            None => seated(path, facets, ax, p, cut, Some(&law))?,
            Some(f) => {
                let mut mesh = facets.to_vec();
                mesh.extend(floor_prism(ax, f, reach(ax, path, cut.radius))?);
                seated(path, &mesh, ax, p, cut, None)?
            }
        };
    }
    Ok(lv)
}

/// Said where the last level stands off the radial over a flat face
/// (`flats`) and a level above it on the radial: at the ends of the band
/// the two rims do not sweep quite the same stock, and the foil between
/// them stands over one stepdown. The numbers are the most that 1,028
/// random jobs read (docs/decisions/8246-flow-flat-spiral.md).
fn foil_note(lv: &Levels, flats: bool) -> Option<String> {
    let has = |floor: bool| lv.cut.iter().any(|(f, _)| f.is_some() == floor);
    (flats && has(true) && has(false)).then(|| {
        format!(
            "{KIND}: over a flat face the last level tilts off the levels above it, so at the ends of the band the \
             outermost rim of the cutter may meet more than one stepdown of stock (up to 1 mm more in our tests), in a \
             foil less than 0.05 mm wide"
        )
    })
}

/// The axial span a level's cutter can reach: its tips' and a cutter
/// radius and a millimetre beyond.
fn reach(ax: &Axis, path: &Toolpath, r: f64) -> (f64, f64) {
    let at = |q: Point3| (q - ax.origin).dot(ax.dir);
    let (lo, hi) = path.moves.iter().flat_map(|m| [at(m.from), at(m.to)]).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    (lo - r - 1.0, hi + r + 1.0)
}

/// The prism about `ax` whose faces touch the cylinder of radius `f`
/// from outside over the axial span `(v0, v1)`: the cylinder lies wholly
/// inside it, and no face stands more than [`SAG`] outside it.
pub fn floor_prism(ax: &Axis, f: f64, (v0, v1): (f64, f64)) -> Result<Vec<Triangle>, GenError> {
    let bad = || GenError::Invalid(format!("{KIND}: a stepdown floor of {f} mm about the axis cannot be laid"));
    let len = ax.dir.dot(ax.dir).sqrt();
    if !(f.is_finite() && f > 0.0 && v0.is_finite() && v1.is_finite() && v1 > v0 && len.is_finite() && len > 0.0) {
        return Err(bad());
    }
    let d = Point3::new(ax.dir.x / len, ax.dir.y / len, ax.dir.z / len);
    let b = super::rotary_flow_unwrap::basis(&Axis { origin: ax.origin, dir: d })?;
    // A face of the n-gon whose inscribed circle has radius `f` stands
    // `f (sec(pi/n) - 1)` out at its corners; `sec x - 1 <= x^2` here.
    let n = (std::f64::consts::PI * (f / SAG).sqrt()).ceil().max(MIN_SIDES);
    if n > MAX_SIDES {
        return Err(bad());
    }
    let n = n as usize;
    let half = std::f64::consts::PI / n as f64;
    let rim = f / half.cos();
    let at = |k: usize, v: f64| {
        let (s, co) = (2.0 * half * k as f64).sin_cos();
        let (x, y) = (rim * co, rim * s);
        Point3::new(
            ax.origin.x + d.x * v + b.e1.x * x + b.e2.x * y,
            ax.origin.y + d.y * v + b.e1.y * x + b.e2.y * y,
            ax.origin.z + d.z * v + b.e1.z * x + b.e2.z * y,
        )
    };
    let mut t = Vec::with_capacity(2 * n);
    for k in 0..n {
        let (a0, b0, a1, b1) = (at(k, v0), at(k + 1, v0), at(k, v1), at(k + 1, v1));
        t.push(Triangle::new(a0, b0, b1));
        t.push(Triangle::new(a0, b1, a1));
    }
    Ok(t)
}

#[cfg(test)]
#[path = "rotary_flow_shaped_ladder_tests.rs"]
mod tests;
