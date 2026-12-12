//! Parallels fitted under the stock in a built-in vise (#789, #6129): box
//! arithmetic in the vise's own frame, from general workholding practice -
//! parallels stand on the vise floor, under the two faces the jaws clamp.

use crate::geometry::{Aabb, Point3, quat_conjugate, quat_rotate_point};
use crate::schema::Location;
use crate::vise::{ViseParams, ViseStyle};

/// How far the stock may stand into a jaw before it is refused (mm): a
/// turned vise's quaternion carries rounding dust.
const JAW_TOL: f64 = 1e-3;

/// Parallels fitted under the stock inside a built-in vise: the height,
/// the spacing, the vise's new pose and the parallels' pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParallelsFit {
    pub height: f64,
    pub spacing: f64,
    pub vise: Location,
    pub parallels: Location,
}

/// The stock box's bounds along the vise's own axes: x across the jaw
/// width, y along the screw, z up from the floor.
fn in_vise_frame(pose: &Location, stock: &Aabb) -> Result<([f64; 3], [f64; 3]), String> {
    let inv = quat_conjugate(pose.rot);
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for k in 0..8 {
        let c = Point3::new(
            if k & 1 == 0 { stock.min.x } else { stock.max.x },
            if k & 2 == 0 { stock.min.y } else { stock.max.y },
            if k & 4 == 0 { stock.min.z } else { stock.max.z },
        );
        let local = quat_rotate_point(inv, Point3::new(c.x - pose.pos.x, c.y - pose.pos.y, c.z - pose.pos.z));
        for (axis, v) in [local.x, local.y, local.z].into_iter().enumerate() {
            if !v.is_finite() {
                return Err("the stock box is not finite".into());
            }
            lo[axis] = lo[axis].min(v);
            hi[axis] = hi[axis].max(v);
        }
    }
    Ok((lo, hi))
}

/// The stock must stand between the two jaws of `vise`: parallels fitted
/// to any other stock would stand where no steel can.
fn between_jaws(vise: &ViseParams, lo: [f64; 3], hi: [f64; 3]) -> Result<(), String> {
    let half_width = 0.5 * vise.jaw_width;
    if hi[0] <= JAW_TOL - half_width || lo[0] >= half_width - JAW_TOL {
        return Err("the stock stands beside the jaws, not between them - move the vise along its jaws to the stock".into());
    }
    // The jaw faces along the screw, and what each face is called.
    let (near, far, near_name, far_name) = match vise.style {
        ViseStyle::Standard => (-vise.opening, 0.0, "the moving jaw", "the fixed jaw"),
        ViseStyle::SelfCentering(_) => (-0.5 * vise.opening, 0.5 * vise.opening, "a jaw", "a jaw"),
    };
    for (over, jaw) in [(hi[1] - far, far_name), (near - lo[1], near_name)] {
        if over > JAW_TOL {
            return Err(format!(
                "the stock reaches {over:.3} mm into {jaw} - move the vise or set its opening so the stock is between the jaws"
            ));
        }
    }
    Ok(())
}

/// Fit parallels `thickness` thick under stock box `stock` inside `vise`
/// standing at `pose`, so the stock's top stands `above` over the jaws:
/// the parallels' height is the jaw height plus `above` less the stock's
/// height (all along the vise's own z), the vise drops so its floor is
/// that far under the stock, and the pair stands on the floor centred
/// under the stock, its outer faces on the stock's two clamped sides
/// (against both jaws when they are closed on it). Refused by name when
/// the stock already stands that high, is not between the jaws, or two
/// parallels do not fit.
pub fn fit_parallels(
    pose: &Location,
    vise: &ViseParams,
    stock: &Aabb,
    thickness: f64,
    above: f64,
) -> Result<ParallelsFit, String> {
    if !above.is_finite() || above < 0.0 {
        return Err(format!("the stock's height over the jaws must be zero or more (got {above} mm)"));
    }
    let (lo, hi) = in_vise_frame(pose, stock)?;
    let tall = hi[2] - lo[2];
    let height = vise.jaw_height + above - tall;
    if height <= 0.0 {
        return Err(format!(
            "the stock is {tall:.3} mm tall: on the vise floor it already stands {:.3} mm over the jaws - no parallels fit under it",
            tall - vise.jaw_height
        ));
    }
    let opening = vise.opening;
    if opening - 2.0 * thickness <= 0.0 {
        return Err(format!(
            "two {thickness:.3} mm parallels do not fit in the vise's {opening:.3} mm jaw opening"
        ));
    }
    between_jaws(vise, lo, hi)?;
    let across = (hi[1] - lo[1]).min(opening);
    let spacing = across - 2.0 * thickness;
    if spacing <= 0.0 {
        return Err(format!(
            "two {thickness:.3} mm parallels do not fit under the stock's {across:.3} mm across the jaws"
        ));
    }
    let drop = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, lo[2] - height));
    let dropped = Location { pos: Point3::new(pose.pos.x + drop.x, pose.pos.y + drop.y, pose.pos.z + drop.z), rot: pose.rot };
    let under = Point3::new(0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.0);
    let mid = quat_rotate_point(pose.rot, under);
    let pos = Point3::new(dropped.pos.x + mid.x, dropped.pos.y + mid.y, dropped.pos.z + mid.z);
    Ok(ParallelsFit { height, spacing, vise: dropped, parallels: Location { pos, rot: pose.rot } })
}
