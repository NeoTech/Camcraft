//! Load checks of the per-operation spindle speed override (#5172). Own
//! design note: a saved override that no spindle can run is corrupt.

use super::*;

/// One operation's `spindle_rpm` (#5172): finite and positive, on a kind
/// that mounts a tool which turns a spindle.
fn validate_op_rpm(name: &str, rpm: Option<f64>, params: &OpParams) -> Result<(), ProjectError> {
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

/// Check before any world write, at load and at save (#5172): each
/// operation's `spindle_rpm` ([`validate_op_rpm`]), and an operation with
/// `spindle_rpm` whose named tool turns no spindle is corrupt.
pub(super) fn validate_ops(entities: &[EntityDto]) -> Result<(), ProjectError> {
    for dto in entities {
        let Some(op) = dto.operation.as_ref().filter(|_| dto.kind.unwrap_or(EntityKind::Model) == EntityKind::Operation)
        else {
            continue;
        };
        if op.spindle_rpm.is_none() {
            continue;
        }
        validate_op_rpm(&dto.name, op.spindle_rpm, &op.params.to_params())?;
        if let Some(tdto) = entities.iter().find_map(|e| {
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
