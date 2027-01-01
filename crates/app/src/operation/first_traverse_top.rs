//! #10170: does the script that writes the program go from one section to the next at the top of the
//! travel of the tool axis? Then only what stands over the first point is in the way of that move.
//!
//! And does the machine of an operation go from cut to cut over the work at all?
//!
//! Provenance: our own reading of our own posts: `xyFirst` in `assets/posts/haas.cps` (#5201) and
//! `onSection` in `assets/posts/heidenhain-klartext.cps` (#5769). No vendor material.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::machine::Kind;
use crate::model;
use crate::schema::Operation;

use super::first_traverse_entry::{SHIPPED_TRUNNION_INDEX_DIGESTS, at_axis_top, shipped_in, with_script};

/// The posts that this is true for: each one that declares it (`at_axis_top`), and the shipped Haas
/// post on a machine that states its safe Z (`G53 G0 Z`, then X Y, then the clearance height). A copy
/// that a user changed, and each other post, reads the strict way: across at the clearance height.
pub(crate) fn crosses_at_top(world: &World, setup: Option<&str>, script: Option<&str>) -> bool {
    // The machine as the post reads it: with none mounted it is the shipped default one.
    let lifts = || crate::posting::machine_value_of(world, setup).get("safeRetractZ").and_then(serde_json::Value::as_f64).is_some_and(f64::is_finite);
    at_axis_top(world, setup, script) || (lifts() && with_script(world, setup, script, |text| shipped_in(text, SHIPPED_TRUNNION_INDEX_DIGESTS)))
}

/// Does the machine go from cut to cut over the work, with its tool upright? A lathe and a wire machine
/// do not. A mill-turn does for each section that its mill post writes: that is the order that the law
/// of the first traverse reads (#3083).
pub(crate) fn goes_over(world: &World, op: &Operation, path: &Toolpath) -> bool {
    use crate::tools::ToolKind::{Form, Groove, Thread, Turning};
    let kind = crate::part_in_spindle::work_kind(world, op.setup.as_deref());
    match kind {
        Kind::Mill | Kind::Plasma | Kind::Waterjet | Kind::Laser | Kind::SinkerEdm => true,
        Kind::Lathe | Kind::WireEdm => false,
        Kind::MillTurn => {
            let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
            let lathe_tool = tool.is_some_and(|t| matches!(t.kind, Turning | Groove | Thread | Form));
            super::first_traverse::mill_order(kind, lathe_tool, &op.params) || super::rotary_traverse::mill_post_rotary(kind, lathe_tool, &op.params, path)
        }
    }
}
