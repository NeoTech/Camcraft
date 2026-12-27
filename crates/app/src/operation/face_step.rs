//! The depth per pass a new Face takes from its tool (#7910; the owner's
//! decision of 23 Dec): at most half the diameter with an end mill (flat or
//! bull-nose), at most 2 mm with a face mill, never deeper than the cutting
//! length. A stepdown that the tool states for the material wins (the
//! cutting-data rows seed after this), and a Face made without a tool keeps
//! the 0.5 mm of the kind.
//!
//! A face mill is a cutter with an indexable body (45 degrees, square
//! shoulder, high feed, round inserts) or one that does not cut to its
//! centre (a shell mill). It takes the smaller of the two numbers, as every
//! other cutter that is no plain end mill does.
//!
//! Provenance: our own defaults, from general machining practice.

use super::OpParams;
use crate::tools::{Tool, ToolKind};

/// An end mill's depth per pass as a share of its diameter.
const END_MILL_SHARE: f64 = 0.5;
/// A face mill's most per pass, mm.
const FACE_MILL_DEPTH: f64 = 2.0;

fn usable(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0).then_some(v)
}

/// Does `tool` face as a face mill, not as an end mill?
fn is_face_mill(tool: &Tool) -> bool {
    tool.indexable.is_some() || !tool.center_cutting
}

/// The depth per pass of a new Face with `tool`, mm; `None` for a tool with
/// no usable diameter.
#[must_use]
pub fn face_step(tool: &Tool) -> Option<f64> {
    let mut step = END_MILL_SHARE * usable(tool.diameter)?;
    let end_mill = matches!(tool.kind, ToolKind::EndMill | ToolKind::BullNose) && !is_face_mill(tool);
    if !end_mill {
        step = step.min(FACE_MILL_DEPTH);
    }
    if let Some(length) = usable(tool.flute_len) {
        step = step.min(length);
    }
    Some(step)
}

/// Set the step of a new Face that has one (a Face in a single level keeps none).
pub(super) fn seed(params: &mut OpParams, tool: &Tool) {
    if let (OpParams::Face { stepdown: stepdown @ Some(_), .. }, Some(step)) = (params, face_step(tool)) {
        *stepdown = Some(step);
    }
}

#[cfg(test)]
#[path = "face_step_tests.rs"]
mod tests;
