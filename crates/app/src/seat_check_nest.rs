//! The walls of a nest in a soft jaw (`seat_check_soft`): where they stand, and how deep the
//! nest is open from the face of its jaw.
//! Provenance: our own geometry of a circle and of straight walls.

use super::{Scene, Soft};
use crate::accessory::nest::{Nest, NestShape};
use crate::held_stock::{Plan, Range, TOL};
use crate::vise_grip::around;

/// The wall of a nest at `x` along its jaw, furthest into the jaw.
fn wall_at(shape: &NestShape, x: f64) -> Option<f64> {
    match shape {
        NestShape::Circle { diameter, centre } => {
            let half = 0.25 * diameter * diameter - (x - centre[0]).powi(2);
            (half >= 0.0).then(|| centre[1] + half.sqrt())
        }
        NestShape::Outline { loops } => {
            let edges = loops.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1)));
            let cross = edges.filter(|(a, b)| (a[0] - x) * (b[0] - x) <= 0.0 && a[0] != b[0]);
            cross.map(|(a, b)| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])).reduce(f64::max)
        }
    }
}

/// How far soft jaw `j` must close before the wall of its nest meets the part,
/// past the play that the nest was cut with; 0 when it meets it. `top`: the
/// height of the jaw's top.
pub(super) fn in_the_nest(s: &Scene, j: &Soft, n: &Nest, top: f64) -> Result<f64, String> {
    let own = Plan::of(&j.steel.at).ok_or("it is tilted")?;
    let faces = s.held.outline(&own, (top - n.depth, top), around(0.0, j.width))?;
    let near = faces.iter().filter_map(|(x, face)| {
        let wall = wall_at(&n.shape, *x).unwrap_or(0.0).max(0.0);
        // Past the back of the jaw the nest is open: no wall there.
        (wall < j.thickness).then_some(wall - face)
    });
    let gap = near.fold(f64::INFINITY, f64::min);
    // The part can lie against the wall of the other jaw: twice the clearance.
    Ok(if gap <= 2.0 * n.clearance + s.held.tol { 0.0 } else { gap })
}

/// How deep a nest is open from the face of its jaw (y = 0) over all of `x`:
/// the highest box on the face that no wall of the nest goes into. 0 when a wall
/// stands at the face there.
pub(super) fn open_depth(shape: &NestShape, x: Range) -> f64 {
    if x.1 <= x.0 {
        return 0.0;
    }
    match shape {
        // Its walls come nearest at the ends of `x`.
        NestShape::Circle { diameter, centre } => {
            let half = |x: f64| (0.25 * diameter * diameter - (x - centre[0]).powi(2)).max(0.0).sqrt();
            let half = half(x.0).min(half(x.1));
            if half > 0.0 && centre[1] - half <= TOL { (centre[1] + half).max(0.0) } else { 0.0 }
        }
        NestShape::Outline { loops } => {
            let (mut depth, mut inside, middle) = (f64::INFINITY, false, 0.5 * (x.0 + x.1));
            for (a, b) in loops.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1))) {
                let y = |x: f64| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]);
                let (from, to) = (a[0].min(b[0]).max(x.0), a[0].max(b[0]).min(x.1));
                if from > to {
                    continue;
                }
                // This wall over `x`: a level or slanted one, or one straight in.
                let (y0, y1) = if a[0] == b[0] { (a[1], b[1]) } else { (y(from), y(to)) };
                if y0.max(y1) > TOL {
                    depth = depth.min(y0.min(y1));
                }
                if (a[0] > middle) != (b[0] > middle) && y(middle) > TOL {
                    inside = !inside;
                }
            }
            if inside && depth > TOL && depth.is_finite() { depth } else { 0.0 }
        }
    }
}

#[cfg(test)]
#[path = "seat_check_nest_tests.rs"]
mod tests;
