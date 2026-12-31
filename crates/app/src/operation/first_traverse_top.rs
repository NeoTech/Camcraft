//! #10170: does the script that writes the program go from one section to the next at the top of the
//! travel of the tool axis? Then only what stands over the first point is in the way of that move.
//!
//! Provenance: our own reading of our own posts: `xyFirst` in `assets/posts/haas.cps` (#5201) and
//! `onSection` in `assets/posts/heidenhain-klartext.cps` (#5769). No vendor material.

use flecs_ecs::prelude::World;

use super::first_traverse_entry::{SHIPPED_TRUNNION_INDEX_DIGESTS, at_axis_top, shipped_in, with_script};

/// The posts that this is true for: each one that declares it (`at_axis_top`), and the shipped Haas
/// post on a machine that states its safe Z (`G53 G0 Z`, then X Y, then the clearance height). A copy
/// that a user changed, and each other post, reads the strict way: across at the clearance height.
pub(crate) fn crosses_at_top(world: &World, setup: Option<&str>, script: Option<&str>) -> bool {
    // The machine as the post reads it: with none mounted it is the shipped default one.
    let lifts = || crate::posting::machine_value_of(world, setup).get("safeRetractZ").and_then(serde_json::Value::as_f64).is_some_and(f64::is_finite);
    at_axis_top(world, setup, script) || (lifts() && with_script(world, setup, script, |text| shipped_in(text, SHIPPED_TRUNNION_INDEX_DIGESTS)))
}
