//! The tilt letters of the moves still to come (#10121), for a post script
//! that must choose where a rotary stands before a run starts.
//!
//! Provenance: original. No vendor material.
//!
//! A script that declares `rotaryRunAhead = true` reads `RunAhead` on the
//! first move that it is given after a rapid: the stated A B C of that move
//! and of each move after it, up to and with the next rapid. A rapid is the
//! one place where the tool is out of the cut, so a run is what the rotary
//! must hold without a lift. A move that states no letters is `null`, and
//! a pose that repeats the one before it is stated one time. The run ends
//! before a section or tool record: no run crosses an index.

use serde_json::{json, Value};

use super::cnc::Record;
use super::js::Script;
use super::js_host::is_true;
use super::PostError;
use crate::cl::MoveKind;

/// The script flag that asks for [`PROP`].
pub const FLAG: &str = "rotaryRunAhead";
/// The property that holds the run.
pub const PROP: &str = "RunAhead";

/// Whether the script declares [`FLAG`].
pub(super) fn asked(script: &mut Script) -> Result<bool, PostError> {
    Ok(is_true(&script.eval_src(&format!("typeof {FLAG} !== 'undefined' && {FLAG} === true"))?))
}

/// The run that starts at the move `records[from]`.
pub(super) fn ahead(records: &[Record], from: usize) -> Value {
    let mut run: Vec<Value> = Vec::new();
    let mut last: Option<Option<[f64; 3]>> = None;
    for r in &records[from..] {
        match r {
            Record::Move(m) => {
                if last != Some(m.abc) {
                    run.push(m.abc.map_or(Value::Null, |abc| json!(abc)));
                    last = Some(m.abc);
                }
                if m.kind == MoveKind::Rapid {
                    break;
                }
            }
            Record::Section { .. } | Record::Tool { .. } => break,
            _ => {}
        }
    }
    Value::Array(run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::post::cnc::MoveRec;

    fn mv(kind: MoveKind, abc: Option<[f64; 3]>) -> Record {
        Record::Move(MoveRec { kind, x: 0.0, y: 0.0, z: 0.0, feed: None, center: None, ccw: false, plane: Default::default(), abc })
    }

    /// The run ends with the next rapid, or before a section record; a pose
    /// that repeats is stated one time, and a move with no letters is null.
    #[test]
    fn a_run_ends_with_the_next_rapid_or_before_a_section() {
        let a = |a: f64| Some([a, 0.0, 0.0]);
        let records = vec![
            mv(MoveKind::Feed, a(10.0)),
            mv(MoveKind::Feed, a(10.0)),
            mv(MoveKind::Feed, None),
            mv(MoveKind::Rapid, a(20.0)),
            mv(MoveKind::Feed, a(30.0)),
            Record::Section { begin: false },
            mv(MoveKind::Feed, a(40.0)),
        ];
        assert_eq!(ahead(&records, 0), json!([[10.0, 0.0, 0.0], null, [20.0, 0.0, 0.0]]));
        assert_eq!(ahead(&records, 4), json!([[30.0, 0.0, 0.0]]));
    }
}
