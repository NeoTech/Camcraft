//! A spindle speed change inside an operation (#6684): the engine's side
//! of the `SPINDLE` record. Provenance: RS-274 / ISO 6983 S word; our own
//! hook contract (`onSpindleChange(rpm)`). No vendor material consulted.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::cnc::Record;
use super::js::Script;
use super::PostError;
use crate::cl::{SpindleChange, Toolpath};

/// Voice the change through the script's `onSpindleChange`, the new
/// speed in the properties too, or refuse it by name when the script
/// does not define the hook: the cut would run on at the speed before.
pub(super) fn fire(
    s: &mut Script,
    base: &mut BTreeMap<String, Value>,
    pos: (f64, f64, f64),
    rpm: f64,
    warnings: &mut Vec<String>,
) -> Result<(), PostError> {
    if !s.hook_exists("onSpindleChange") {
        warnings.push(unvoiced(base, rpm));
        return Ok(());
    }
    base.insert("SpindleSpeed".into(), json!(rpm));
    s.set_properties(&super::engine::merged(base, &BTreeMap::new(), pos))?;
    s.set_current(pos.0, pos.1, pos.2)?;
    s.call("onSpindleChange", &json!(rpm).to_string())?;
    Ok(())
}

/// The refusal of a change through a script that cannot write one.
#[must_use]
pub(super) fn unvoiced(base: &BTreeMap<String, Value>, rpm: f64) -> String {
    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
    format!(
        "{who}changes the spindle speed to {rpm:.0} rpm inside the operation, but this post script does not define onSpindleChange - it would cut on at the speed before; use a post that writes a spindle change, or clear the boundary pass rpm"
    )
}

/// The changes of `t` the dump may write: all of them when each sits on
/// its move, in move order; none, and a refusal by name, when one does
/// not - its S word would land at a wrong move, or not at all.
pub(super) fn trusted<'t>(t: &'t Toolpath, op_name: &str, out: &mut Vec<Record>) -> &'t [SpindleChange] {
    if crate::cl::spindle_changes_sane(&t.spindle, &t.moves) {
        return &t.spindle;
    }
    out.push(Record::Warn {
        text: format!("operation {op_name}: its spindle speed changes do not sit on their moves - refused; generate it again"),
        info: None,
    });
    &[]
}

/// The record of one change; a change back (`rpm` `None`) runs at the
/// section's own `section_rpm`, which must be a speed.
pub(super) fn record(c: &SpindleChange, section_rpm: f64, op_name: &str) -> Record {
    match c.rpm.unwrap_or(section_rpm) {
        rpm if rpm.is_finite() && rpm > 0.0 => Record::Spindle { rpm },
        rpm => Record::Warn { text: format!("operation {op_name}: a spindle change back to {rpm} rpm is not a speed - refused"), info: None },
    }
}

/// The words of a `SPINDLE` line after its head: the rpm x1000, like a
/// feed - one word, a finite positive speed, or the line is refused.
pub(super) fn parse<'a>(mut words: impl Iterator<Item = &'a str>) -> Result<Record, String> {
    let w = words.next().ok_or_else(|| "SPINDLE needs an rpm".to_owned())?;
    let v = w.parse::<f64>().map_err(|_| format!("SPINDLE rpm {w:?}"))? / 1000.0;
    if !v.is_finite() || v <= 0.0 {
        return Err(format!("SPINDLE rpm {w:?} is not a positive speed"));
    }
    if let Some(extra) = words.next() {
        return Err(format!("SPINDLE takes one word, found {extra:?}"));
    }
    Ok(Record::Spindle { rpm: v })
}
