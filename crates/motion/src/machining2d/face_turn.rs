//! Plane rotation helpers for angled `Face` passes (#9902): validates
//! `direction_angle` (degrees CCW from +X, in `[0, 360)`) and rotates the
//! region, standing solids, keep-outs, picks, toolpath, and refusal spots
//! between work coordinates and the laid pass frame.
//!
//! Provenance: standard 2D rotation matrix (general linear algebra), matching
//! CamCraft's `boundary_turn` lattice quantization; no vendor material consulted.

use crate::cl::{ArcPlane, Toolpath, lattice};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::path_picks::PathPicks;

use super::gen_error::GenError;

/// Refuses a Face `direction_angle` outside `[0, 360)` degrees (or non-finite),
/// matching `Finish3D`'s Parallel `direction_angle` convention.
#[must_use]
pub fn face_direction_angle_refusal(direction_angle: f64) -> Option<&'static str> {
    (!(0.0..360.0).contains(&direction_angle))
        .then_some("Face direction angle must be at least 0 and less than 360 degrees")
}

/// Exact `(sin, cos)` for quarter-turn multiples, `a.sin_cos()` elsewhere.
pub(super) fn exact_sin_cos(a: f64) -> (f64, f64) {
    let q = a / std::f64::consts::FRAC_PI_2;
    if (q - q.round()).abs() < 1e-12 {
        return match (q.round() as i64).rem_euclid(4) {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    a.sin_cos()
}

pub(super) fn turn_point(p: Point2, a: f64) -> Point2 {
    if a == 0.0 {
        return p;
    }
    let (s, c) = exact_sin_cos(a);
    Point2::new(c * p.x - s * p.y, s * p.x + c * p.y)
}

pub(super) fn turn_region(r: &Region, a: f64) -> Result<Region, GenError> {
    if a == 0.0 {
        return Ok(r.clone());
    }
    let (s, c) = exact_sin_cos(a);
    let mut loops = Vec::with_capacity(r.loops().len());
    for l in r.loops() {
        loops.push(Loop::new(
            l.points().iter().map(|p| Point2::new(c * p.x - s * p.y, s * p.x + c * p.y)).collect(),
        )?);
    }
    Ok(Region::new(loops)?)
}

pub(super) fn turn_picks(picks: &PathPicks, a: f64) -> PathPicks {
    let mut out = picks.clone();
    if a == 0.0 {
        return out;
    }
    for k in out.start.iter_mut().chain(&mut out.exit) {
        k.xy = turn_point(k.xy, a);
    }
    out
}

pub(super) fn turn_path(path: Toolpath, a: f64) -> Result<Toolpath, GenError> {
    if a == 0.0 {
        return Ok(path);
    }
    let (s, c) = exact_sin_cos(a);
    let rot = |p: Point3| Point3::new(lattice(c * p.x - s * p.y), lattice(s * p.x + c * p.y), p.z);
    let mut out = path;
    for m in &mut out.moves {
        m.from = rot(m.from);
        m.to = rot(m.to);
        if let Some(arc) = &mut m.arc {
            if arc.plane != ArcPlane::Xy {
                return Err(GenError::Invalid(
                    "the facing path carries an arc outside the XY plane and cannot be rotated by Direction angle".into(),
                ));
            }
            let p = arc.center;
            arc.center = Point2::new(lattice(c * p.x - s * p.y), lattice(s * p.x + c * p.y));
        }
    }
    Ok(out)
}

pub(super) fn turn_refusal(e: GenError, a: f64) -> GenError {
    if a == 0.0 {
        return e;
    }
    let (s, c) = exact_sin_cos(a);
    e.map_location(|p| Point3::new(lattice(c * p.x - s * p.y), lattice(s * p.x + c * p.y), p.z))
        .map_ghost(|t| turn_path(t.clone(), a).unwrap_or_default())
}
