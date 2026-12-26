//! The 3D Finish page's "Stock to leave" row (#8072, slice 2), with the
//! cusp height rows under it (moved here from the page, which is over the
//! file size limit). The row edits the page draft; Apply sends the undoable
//! `EditOperationParams`. A draft that the command will refuse for the
//! drafted tool is named ahead of Apply, in the command's own words, by the
//! state word and the Issues row of #6300.
//! Provenance: our own page code over the slice 1 refusal; no vendor
//! material consulted.

use super::super::fields::*;
use camcraft_app::operation::{finish3d_tool, tool_gate};
use camcraft_app::schema::Operation;

/// What the row does: its hint.
const LEAVE_HINT: &str = "the ball stays this far off the model along the surface normal, for a later finish pass or for sanding; 0 cuts to size. Ball-nose only: with a flat end mill or bull-nose it must be 0. A negative value is refused";

/// "Stock to leave" and "Cusp height", in that order.
pub(crate) fn rows(ui: &mut Ui, u: Unit, stock_to_leave: &mut f64, cusp_height: &mut f64) {
    prop_row(ui, "Stock to leave", |ui| num(ui, u, stock_to_leave));
    hint(ui, LEAVE_HINT);
    prop_row(ui, "Cusp height", |ui| num(ui, u, cusp_height));
    hint(ui, "surface finish: the highest ridge left between adjacent passes, by the scallop law. Levels drop by 2 x sqrt(tool radius x cusp height), so the cusp under the ball is about the cusp height (a little more at a coarse cusp height)");
    hint(ui, "stepdown follows from cusp height and tool - it is not a second knob");
}

/// Why the command door will refuse the page draft on Apply: for another
/// drafted tool, first that its kind can cut a 3D Finish, as the link door
/// asks; then the parameter refusals of `feedback::apply_refusal`, then the
/// 3D Finish tool law for the drafted tool. The law is asked only when the draft changes the tool, the
/// pattern or the stock to leave, as the edit commands ask it, and of the
/// drafted values, which are what Apply lands.
pub(crate) fn draft_refusal(world: &World, live: Option<&Operation>, tool: &str, draft: &OpParams) -> Option<String> {
    if matches!(draft, OpParams::Finish3D { .. })
        && live.is_some_and(|l| l.tool != tool)
        && let Some(why) = tool_gate::tool_refusal(world, draft.kind().info(), tool, tool_gate::requests_reverse(draft))
    {
        return Some(format!("{why}."));
    }
    crate::feedback::apply_refusal(live.map(|o| &o.params), draft).or_else(|| {
        let live = live?;
        let (OpParams::Finish3D { pattern, stock_to_leave, .. }, OpParams::Finish3D { pattern: p0, stock_to_leave: l0, .. }) = (draft, &live.params) else {
            return None;
        };
        if tool == live.tool && pattern == p0 && stock_to_leave == l0 {
            return None;
        }
        finish3d_tool::door(world, draft, tool).map(|why| format!("{why}."))
    })
}

#[cfg(test)]
#[path = "tests/finish3d_leave_row.rs"]
mod tests;
