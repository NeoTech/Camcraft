//! #10260: the cached path of an operation with its first rapid as the post sends it, for the live laws of the steel: `first_traverse::as_posted` over the inputs of the document. Provenance: our own seam over `verify::posted_start` (#10187); no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::schema::Operation;
use crate::verify;

/// The first rapid from the clearance height down, in the two ways that a post can take it.
pub(crate) struct Opening {
    /// The whole path, its first rapid with the lean of its end held. Each move number is that of the path.
    pub held: Toolpath,
    /// The first rapid alone, with the head in its turn from upright ([`verify::turning_start`]). `None`: it does not lean.
    pub turning: Option<Toolpath>,
}

/// The opening of `path`, or `None` where the path states that way itself or its
/// operation opens at its clearance ([`super::first_traverse::opens_low`]).
///
/// No operation that opens low has a tilted plane, so its heights are those of
/// the setup.
///
/// # Errors
/// By name, when the clearance height cannot be read: the way down is then not
/// known, and no verdict is no pass.
pub(crate) fn of(world: &World, op: &Operation, path: &Toolpath) -> Result<Option<Opening>, String> {
    if !super::first_traverse::opens_low(&op.params) {
        return Ok(None);
    }
    let setup = op.setup.as_deref();
    let kind = crate::part_in_spindle::work_kind(world, setup);
    let lathe_tool = crate::model::find_by_name(world, &op.tool)
        .and_then(|t| crate::model::tool_of(world, &t))
        .is_some_and(|t| {
            matches!(
                t.kind,
                crate::tools::ToolKind::Turning
                    | crate::tools::ToolKind::Groove
                    | crate::tools::ToolKind::Thread
                    | crate::tools::ToolKind::Form
            )
        });
    let mill = super::first_traverse::mill_order(kind, lathe_tool, &op.params);
    let hs = super::resolve_params(world, setup, Some(&op.src), &op.params)
        .map_err(|e| format!("its way down from the clearance height cannot be read: {e}"))?;
    let held = super::first_traverse::as_posted(path, &op.params, mill, hs.clearance);
    Ok(held.map(|held| Opening { turning: verify::turning_start(&held), held }))
}
