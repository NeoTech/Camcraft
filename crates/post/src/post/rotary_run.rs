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

    /// A tool record ends the run as a section record does.
    #[test]
    fn a_run_ends_before_a_tool_record() {
        let a = |a: f64| Some([a, 0.0, 0.0]);
        let records = vec![mv(MoveKind::Feed, a(10.0)), Record::Tool { number: 2, name: "ball".into() }, mv(MoveKind::Feed, a(40.0))];
        assert_eq!(ahead(&records, 0), json!([[10.0, 0.0, 0.0]]));
    }

    /// The LinuxCNC post reads a run of more poses than one script loop
    /// may pass (1,000,000): the span is that of the whole run.
    #[test]
    fn the_linuxcnc_post_reads_a_run_longer_than_one_script_loop() {
        let mut s = Script::load(include_str!("../../../../assets/posts/linuxcnc.cps")).expect("loads");
        let span = s
            .eval_src("aSection = 0; var long = []; function more() { for (var i = 0; i < 10000; i++) { long.push([i % 2 ? 90 : 0, 0, 0]); } } for (var c = 0; c < 101; c++) { more(); } long[1009999] = [-45, 0, 0]; JSON.stringify(runSpan(long))")
            .expect("no loop limit");
        assert_eq!(span.as_string().map(|t| t.to_std_string_escaped()).as_deref(), Some("[-45,90]"));
    }
}
