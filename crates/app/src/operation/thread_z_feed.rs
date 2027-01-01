//! #10340: refuse a lathe Threading op whose required Z feed (`rpm * pitch`)
//! exceeds the mounted machine's `Z.max_normal_speed`.
//!
//! Single-point threading advances Z by one pitch per spindle revolution, so
//! the synchronized Z slide speed is `rpm * pitch`. `AxisLimits::feed` is
//! already converted to canonical mm/min by `camcraft_post::machine`.
//! Provenance: basic lathe threading kinematics; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::machine::Machine;
use crate::machining2d::GenError;
use crate::model;
use crate::operation::OpParams;

/// The mounted machine's linear Z feed ceiling in mm/min, if stated.
#[must_use]
pub(super) fn z_feed_limit(machine: &Machine) -> Option<f64> {
    machine
        .axes
        .iter()
        .find(|a| !a.rotary && a.name == "Z")
        .and_then(|a| a.feed)
        .filter(|v| v.is_finite() && *v > 0.0)
}

/// Refuse `op_name` when `rpm * pitch` exceeds `z_limit` (mm/min).
pub(super) fn check(op_name: &str, rpm: f64, pitch: f64, z_limit: Option<f64>) -> Result<(), GenError> {
    let Some(limit) = z_limit.filter(|v| v.is_finite() && *v > 0.0) else {
        return Ok(());
    };
    if !rpm.is_finite() || rpm <= 0.0 || !pitch.is_finite() || pitch <= 0.0 {
        return Ok(());
    }
    let needed = rpm * pitch;
    if needed <= limit + 1e-6 {
        return Ok(());
    }
    let max_rpm = ((limit / pitch) + 1e-9).floor() as u64;
    let who = if op_name.is_empty() { "Threading" } else { op_name };
    Err(GenError::Invalid(format!(
        "{who}: threading Z feed {needed:.0} mm/min ({rpm:.0} rpm x {pitch} mm pitch) \
         exceeds the machine Z feed limit of {limit:.0} mm/min; largest allowed speed is {max_rpm} rpm"
    )))
}

/// Post-gate check for active threading ops whose saved path or changed
/// machine/tool speed exceeds the mounted machine's Z feed ceiling.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    crate::active_program::membership(world)
        .active
        .iter()
        .filter_map(|(name, e)| {
            let op = model::operation_of(world, e)?;
            let OpParams::Threading { pitch, .. } = &op.params else {
                return None;
            };
            let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t))?;
            let mounted = crate::machine::of_setup(world, op.setup.as_deref()).1;
            let rpm = crate::posting::posted_rpm_in(world, &op, &tool);
            check(name, rpm, *pitch, mounted.as_ref().and_then(z_feed_limit)).err().map(|e| e.to_string())
        })
        .collect()
}
