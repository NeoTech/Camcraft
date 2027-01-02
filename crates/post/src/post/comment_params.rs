//! The commentary PARAMs of a dump (#257), moved out of `post/mod.rs`
//! unchanged (#6684, the 400-line law).
//!
//! Provenance: our own stream (`docs/CNC-INTERMEDIATE.md`); the names are
//! our own PARAM vocabulary.

use serde_json::json;

use super::cnc::Record;
use super::Dump;

/// The commentary PARAMs (#257): optional, each written only when
/// stated, so a stream without them reads exactly as before and a
/// script that does not know them ignores them.
pub(super) fn comment_params(d: &Dump, out: &mut Vec<Record>) {
    let texts = [
        ("OperationKind", d.op_kind),
        ("SetupName", d.setup_name),
        ("ToolKind", d.tool_kind),
        ("ToolTipForm", d.tool_tip_form),
        ("ToolFormPreset", d.tool_form_preset),
    ];
    for (name, v) in texts {
        if !v.is_empty() {
            out.push(Record::Param { name: name.into(), value: json!(v) });
        }
    }
    if d.tool_corner_r.is_finite() && d.tool_corner_r > 0.0 {
        out.push(Record::Param { name: "ToolCornerRadius".into(), value: json!(d.tool_corner_r) });
    }
    if d.tool_tip_diameter.is_finite() && d.tool_tip_diameter > 0.0 {
        out.push(Record::Param { name: "ToolTipDiameter".into(), value: json!(d.tool_tip_diameter) });
    }
    if let Some(q) = d.tool_orientation {
        out.push(Record::Param { name: "ToolOrientation".into(), value: json!(q) });
    }
}
