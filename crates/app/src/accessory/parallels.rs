//! Parallels fitted under the stock inside a built-in vise (#789): to a height of the
//! stock over the jaws, or with the bars that the user has. The one rule for both.
//!
//! Provenance: our own geometry; parallels under the work in a vise are common shop
//! practice.

use crate::geometry::{Aabb, Point3, quat_conjugate, quat_rotate_point};
use crate::schema::Location;
use crate::vise::ViseParams;
use crate::vise_grip::{self, EDGE};

/// Parallels fitted under the stock inside a built-in vise: the height,
/// the spacing, the vise's new pose and the parallels' pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParallelsFit {
    pub height: f64,
    pub spacing: f64,
    pub vise: Location,
    pub parallels: Location,
}

/// What the user states: how far the top of the stock stands over the jaws, or how high
/// the bars are (mm). The other one follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rise {
    Above(f64),
    Bars(f64),
}

impl Rise {
    /// How far a stock `tall` mm high then stands over jaws `jaw_height` mm high. Real bars
    /// can leave its top under the jaws, as the vise floor does.
    ///
    /// # Errors
    /// The stated height is no height, or the jaws would hold less than an edge.
    pub fn above(self, jaw_height: f64, tall: f64) -> Result<f64, String> {
        match self {
            Self::Above(above) if above.is_finite() && above >= 0.0 => Ok(above),
            Self::Above(above) => Err(format!("the stock's height over the jaws must be zero or more (got {above} mm)")),
            Self::Bars(height) => {
                if !height.is_finite() || height <= 0.0 {
                    return Err(format!("the height of the parallels must be more than zero (got {height} mm)"));
                }
                let grip = jaw_height - height;
                if grip <= 0.0 {
                    return Err("higher than the jaws hold".to_owned());
                }
                if grip.min(tall) < EDGE {
                    return Err(format!("the jaws would hold less than {EDGE} mm of the stock"));
                }
                Ok(tall - grip)
            }
        }
    }
}

/// Fit parallels `thickness` thick under stock box `stock` inside `vise`
/// standing at `pose`, so the stock stands as `rise` says: the
/// parallels' height is the jaw height plus the height over the jaws less the stock's height
/// (all along the vise's own z), the vise drops so its floor is that far
/// under the stock, and the pair stands on the floor against both jaws, where
/// `vise_grip::jaws` has them. Refused by name when the stock already stands
/// that high, or two parallels do not fit in the opening.
pub fn fit_parallels(pose: &Location, vise: &ViseParams, stock: &Aabb, thickness: f64, rise: Rise) -> Result<ParallelsFit, String> {
    let (jaw_height, opening, jaws) = (vise.jaw_height, vise.opening, vise_grip::jaws(vise));
    if let Rise::Above(_) = rise {
        rise.above(jaw_height, 0.0)?;
    }
    let inv = quat_conjugate(pose.rot);
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for k in 0..8 {
        let c = Point3::new(
            if k & 1 == 0 { stock.min.x } else { stock.max.x },
            if k & 2 == 0 { stock.min.y } else { stock.max.y },
            if k & 4 == 0 { stock.min.z } else { stock.max.z },
        );
        let local = quat_rotate_point(inv, c - pose.pos);
        lo = lo.min(local.z);
        hi = hi.max(local.z);
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return Err("the stock box is not finite".into());
    }
    let tall = hi - lo;
    let above = rise.above(jaw_height, tall)?;
    let height = match rise {
        Rise::Above(_) => jaw_height + above - tall,
        // The real bars, to the last bit.
        Rise::Bars(height) => height,
    };
    if height <= 0.0 {
        return Err(format!(
            "the stock is {tall:.3} mm tall: on the vise floor it already stands {:.3} mm over the jaws - no parallels fit under it",
            tall - jaw_height
        ));
    }
    let spacing = opening - 2.0 * thickness;
    if spacing <= 0.0 {
        return Err(format!(
            "two {thickness:.3} mm parallels do not fit in the vise's {opening:.3} mm jaw opening"
        ));
    }
    let drop = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, lo - height));
    let vise = Location { pos: Point3::new(pose.pos.x + drop.x, pose.pos.y + drop.y, pose.pos.z + drop.z), rot: pose.rot };
    let mid = quat_rotate_point(pose.rot, Point3::new(0.0, 0.5 * (jaws.0 + jaws.1), 0.0));
    let parallels = Location { pos: Point3::new(vise.pos.x + mid.x, vise.pos.y + mid.y, vise.pos.z + mid.z), rot: pose.rot };
    Ok(ParallelsFit { height, spacing, vise, parallels })
}
