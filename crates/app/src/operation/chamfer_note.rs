//! 2D Chamfer ride-edge note lookup (#4668), split out of
//! `material_source` so `material_source.rs` stays within the 400-line law.
//!
//! Provenance: our own domain model - specced from public documentation of
//! commercial CAM workflows; no vendor source was consulted.

use super::material::{Material, section};
use super::*;

pub(super) fn chamfer_ride_with_note(
    material: &Material,
    frame: Option<&crate::cl::TiltedFrame>,
    width: f64,
    angle_deg: f64,
    z: f64,
    oz: f64,
) -> Result<(Region, Option<String>), GenError> {
    let z = z - oz;
    let corner_z = z - width * angle_deg.to_radians().tan();
    let top = section(&material.facets, &material.bodies, z)?;
    let wall = section(&material.facets, &material.bodies, corner_z)?;
    // #2929: the section half way down tells a drafted wall (one
    // straight face) from a modelled chamfer.
    let mid = section(&material.facets, &material.bodies, (z + corner_z) * 0.5)?;
    let lean = crate::machining2d::chamfer_wall_lean(frame, z - corner_z);
    crate::machining2d::chamfer_ride_loops_with_note(&top, &mid, &wall, width, z - corner_z, corner_z, lean)
}

pub(super) fn chamfer_ride_note(
    z: f64,
    params: &OpParams,
    material: &Material,
    frame: Option<&crate::cl::TiltedFrame>,
) -> Option<String> {
    let OpParams::Chamfer2D { width, angle_deg, .. } = params else {
        return None;
    };
    let oz = frame.map_or(0.0, |f| f.origin.z);
    chamfer_ride_with_note(material, frame, *width, *angle_deg, z, oz).ok().and_then(|(_, n)| n)
}
