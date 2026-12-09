//! Load checks of the per-operation spindle speed override (#5172). Own
//! design note: a saved override that no spindle can run is corrupt.

use super::*;

/// One operation's `spindle_rpm` (#5172): finite and positive, on a kind
/// that mounts a tool which turns a spindle.
pub(super) fn validate_op_rpm(name: &str, rpm: Option<f64>, params: &OpParams) -> Result<(), ProjectError> {
    let Some(rpm) = rpm else { return Ok(()) };
    if !rpm.is_finite() || rpm <= 0.0 {
        return Err(corrupt(format!("'{name}' has invalid operation spindle speed {rpm}")));
    }
    let info = params.kind().info();
    if !info.mounts_tool() || !info.tool_kinds.iter().any(|t| crate::posting::spins_spindle(*t)) {
        return Err(corrupt(format!("'{name}' ({}) cannot carry a spindle speed override", params.kind())));
    }
    Ok(())
}

/// Cross-entity check before any world write (#5172): an operation with
/// `spindle_rpm` whose named tool turns no spindle is corrupt.
pub(super) fn validate_op_tools(entities: &[EntityDto]) -> Result<(), ProjectError> {
    for dto in entities {
        if dto.kind.unwrap_or(EntityKind::Model) == EntityKind::Operation
            && let Some(op) = &dto.operation
            && op.spindle_rpm.is_some()
            && let Some(tdto) = entities.iter().find_map(|e| {
                (e.kind.unwrap_or(EntityKind::Model) == EntityKind::Tool && e.name == op.tool)
                    .then_some(e.tool.as_ref())
                    .flatten()
            })
        {
            let tool = tdto.to_tool();
            if !crate::posting::spins_spindle(tool.kind) {
                return Err(corrupt(format!(
                    "'{}' uses tool '{}' ({}) which turns no spindle and cannot carry a spindle speed override",
                    dto.name, op.tool, tool.kind
                )));
            }
        }
    }
    Ok(())
}
