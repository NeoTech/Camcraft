//! The machine and post views of the work spindles (#4599 part a).
//!
//! Provenance: clean-room mirror of `Machine::work_spindles` for the post scripts, specced in
//! docs/decisions/4599-sub-spindle.md 4.1.

use crate::machine::Machine;
use serde_json::{Map, Value, json};

/// Puts `workSpindles` on the mirror when the machine has any.
pub(super) fn mirror(m: &Machine, out: &mut Map<String, Value>) {
    if !m.work_spindles.is_empty() {
        out.insert("workSpindles".to_owned(), props_of(m));
    }
}

fn props_of(m: &Machine) -> Value {
    Value::Array(
        m.work_spindles
            .iter()
            .map(|w| {
                json!({
                    "id": w.id,
                    "min": w.min_speed,
                    "max": w.max_speed,
                    "power": w.power,
                    "zAxis": w.z_axis,
                    "cAxis": w.c_axis,
                    "zSense": w.z_sense.map(|z| z.word()),
                    "transfer": w.transfer.as_ref().map_or(Value::Null, crate::machine::TransferCodes::props),
                    "spindleWords": w.spindle_words.as_ref().map_or(Value::Null, crate::machine::SpindleCodes::props),
                })
            })
            .collect(),
    )
}

/// The work spindles in the script's shape: the mirror's list, or (#4599 part d) a raw file's
/// own, read by the one parser of that grammar. `[]` when the input states none, or when the raw
/// file does not parse (the engine has refused such a file before any script runs).
pub(super) fn listed(m: &Value) -> Value {
    if let Some(list) = m.get("workSpindles").filter(|v| v.is_array()) {
        return list.clone();
    }
    if m.pointer("/kinematics/default/parts").is_some()
        && let Ok(parsed) = crate::machine::parse_mch(&m.to_string())
    {
        return props_of(&parsed);
    }
    json!([])
}

/// `machine.workSpindles` for the script: [`listed`].
pub(super) fn script_props(m: &Value, props: &mut Value) {
    if let Some(o) = props.as_object_mut() {
        o.insert("workSpindles".to_owned(), listed(m));
    }
}
