//! #10170: does the machine of an operation go from cut to cut over the work at all?
//!
//! Provenance: our own reading of our own machine kinds and posts. No vendor material.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::machine::Kind;
use crate::model;
use crate::schema::Operation;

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
