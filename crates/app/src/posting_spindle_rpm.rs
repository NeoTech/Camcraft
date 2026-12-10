//! The spindle speed that a program commands for one operation, with the
//! per-operation override of #5172. Source: RS-274 / ISO 6983 S, G96 and
//! G97 words; own design note.

/// Whether `kind` turns a spindle that an operation can override (#5172).
#[must_use]
pub const fn spins_spindle(kind: crate::tools::ToolKind) -> bool {
    !matches!(
        kind,
        crate::tools::ToolKind::Probe
            | crate::tools::ToolKind::Torch
            | crate::tools::ToolKind::Electrode
            | crate::tools::ToolKind::Waterjet
            | crate::tools::ToolKind::Laser
            | crate::tools::ToolKind::Wire
    )
}

/// The spindle speed a program commands for `tool`, rpm (#565): a touch
/// probe is never spun (0 - its catalog `rpm` is never posted, and the
/// posts start no spindle for it, #523); every cutter runs its own. The
/// one answer the post and the machine's spindle-range check both read.
#[must_use]
pub fn posted_rpm(tool: &crate::tools::Tool) -> f64 {
    // A torch or wire states rpm 0 by law (#670, #2011): no spindle word, like a probe.
    if matches!(tool.kind, crate::tools::ToolKind::Probe | crate::tools::ToolKind::Torch | crate::tools::ToolKind::Wire) { 0.0 } else { tool.rpm }
}

/// The spindle speed a program commands for `op` with `tool`, rpm (#5172):
/// takes `op.spindle_rpm` when set (on a tool that turns a spindle), else
/// the tool's rpm ([`posted_rpm`] for a spindle tool).
#[must_use]
pub fn posted_rpm_for(op: &crate::schema::Operation, tool: &crate::tools::Tool) -> f64 {
    if !spins_spindle(tool.kind) {
        0.0
    } else {
        op.spindle_rpm.unwrap_or(tool.rpm)
    }
}

/// True when `op` with `tool` posts constant RPM (`G97`) rather than
/// constant surface speed (`G96`): an explicit `op.spindle_rpm` override
/// always runs constant RPM (#5172).
#[must_use]
pub fn is_g97(op: &crate::schema::Operation, tool: &crate::tools::Tool) -> bool {
    op.spindle_rpm.is_some() || crate::cutting_turn::css_of(&op.params, tool).is_none()
}
