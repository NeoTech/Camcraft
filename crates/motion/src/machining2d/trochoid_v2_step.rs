//! The forward step of a V2 Trochoidal Slot (#4897), and the one gate that a
//! finished path passes. The contact angle can rise at one step and fall again
//! at a smaller one, so the search reads each step down to its bounds, and a
//! refusal names the least angle that was read.
//! Provenance: our own; `docs/decisions/4897-v2-trochoidal-slot.md`.

use super::check::{self, Slot};
use super::{Found, MAX_STROKES, TrochoidParams, geometry, level, refuse};
use crate::cl::Toolpath;
use crate::geo2d::Region;
use crate::machining2d::face::GenError;
use crate::machining2d::trochoid_air::lifted_cut;

/// The factor and the count of the forward steps that are tried.
const STEP_SHRINK: f64 = 0.8;
const STEP_TRIES: usize = 8;

/// The largest forward step, from the user's down, whose first level at `z`
/// holds the engagement limit.
pub(super) fn search(slot: &Slot, wall: &Region, p: &TrochoidParams, z: f64, top: f64) -> Result<Found, GenError> {
    let mut step = p.step;
    // The least angle over the limit with its refusal, and the refusal of the
    // first step that has no path.
    let (mut least, mut no_path): (Option<(f64, GenError)>, Option<GenError>) = (None, None);
    for _ in 0..STEP_TRIES {
        crate::cancel::check_inner()?;
        // A smaller step has more strokes: no later try can pass this bound.
        if step < p.step && (slot.len + 2.0 * slot.h) / step > MAX_STROKES {
            break;
        }
        match level(slot, p, z, top, step) {
            Ok((path, strokes)) => {
                let (deg, at) = check::angle(slot, wall, &path)?;
                if deg <= p.max_engagement {
                    return Ok(Found { step, deg, strokes, by_limit: least.is_some() });
                }
                if least.as_ref().is_some_and(|l| deg >= l.0) {
                    step *= STEP_SHRINK;
                    continue;
                }
                let text = format!(
                    "is refused: the tool is engaged {deg:.1} deg near X{:.3} Y{:.3} at a {step:.3} mm step, above the limit {:.1} deg; that is the lowest of the steps that were tried",
                    at.x, at.y, p.max_engagement
                );
                least = Some((deg, refuse(&text)));
            }
            Err(GenError::Cancelled) => return Err(GenError::Cancelled),
            Err(e) => no_path = no_path.or(Some(e)),
        }
        step *= STEP_SHRINK;
    }
    Err(least.map(|l| l.1).or(no_path).unwrap_or_else(|| refuse("is refused: no forward step was tried")))
}

/// The proofs of a finished `path` over the floors `zs`, and its contact
/// angle: the limit on one stock for all levels (`one` is the reading of a
/// path of one level), the walls and the floor of each level, the lifted
/// returns, and one chain of finite moves.
pub(super) fn proved(slot: &Slot, wall: &Region, p: &TrochoidParams, path: &Toolpath, zs: &[f64], top: f64, one: f64) -> Result<f64, GenError> {
    if !path.all_finite() || !path.is_chained() {
        return Err(refuse("is refused: the levels do not make one path"));
    }
    for &z in zs {
        crate::cancel::check_inner()?;
        check::covers(slot, path, z)?;
    }
    let mut stock = check::stock(slot, wall, top, p.bottom_z)?;
    if let Some(at) = geometry(lifted_cut(path, &mut stock, slot.r))? {
        return Err(refuse(&format!("is refused: a lifted return at X{:.3} Y{:.3} would cut stock", at.x, at.y)));
    }
    if zs.len() == 1 { Ok(one) } else { check::load(slot, wall, path, p.max_engagement) }
}
