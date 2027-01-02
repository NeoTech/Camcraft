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
use std::collections::BTreeMap;

use super::cnc::{MoveRec, Record};
use super::js::Script;
use super::js_host::is_true;
use super::PostError;
use crate::cl::MoveKind;

/// The script flag that asks for [`PROP`].
pub const FLAG: &str = "rotaryRunAhead";
/// The property that holds the run.
pub const PROP: &str = "RunAhead";

/// Whether the script declares [`FLAG`]: a stated `true` and nothing else.
fn asked(script: &mut Script) -> Result<bool, PostError> {
    Ok(is_true(&script.eval_src(&format!("typeof {FLAG} !== 'undefined' && {FLAG} === true"))?))
}

/// The look-ahead of one program: whether its script asks for the run, and
/// whether the last move that the script was given was a rapid.
pub(super) struct Ahead {
    on: bool,
    after_rapid: bool,
}

impl Ahead {
    pub(super) fn of(script: &mut Script) -> Result<Self, PostError> {
        Ok(Self { on: asked(script)?, after_rapid: false })
    }

    /// Adds [`PROP`] to the properties of piece `k` of the move
    /// `records[i]`, when that piece is the first that the script gets
    /// after a rapid.
    pub(super) fn extend(&self, p: &mut BTreeMap<String, Value>, records: &[Record], i: usize, k: usize) {
        if self.on && self.after_rapid && k == 0 {
            p.insert(PROP.into(), ahead(records, i));
        }
    }

    /// The script was given `piece`. A move that the engine keeps from the
    /// script (a repeat) is not told here, so it does not lose the run.
    pub(super) fn saw(&mut self, piece: &MoveRec) {
        self.after_rapid = piece.kind == MoveKind::Rapid && piece.center.is_none();
    }
}

/// The run that starts at the move `records[from]`.
fn ahead(records: &[Record], from: usize) -> Value {
    let mut run: Vec<Value> = Vec::new();
    let mut last: Option<Option<[f64; 3]>> = None;
    for r in records.iter().skip(from) {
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

    /// The LinuxCNC post reads a run of more poses than the loops of one
    /// script call may pass (1,000,000). Each pose counts: the two ends of
    /// the span stand on the last pose of a piece. A move that tilts off
    /// the A axis gives no span.
    #[test]
    fn the_linuxcnc_post_reads_a_run_longer_than_one_script_loop() {
        let mut s = Script::load(include_str!("../../../../assets/posts/linuxcnc.cps")).expect("loads");
        let build = "aSection = 0; var long = []; function more() { for (var i = 0; i < 10000; i++) { long.push([i % 2 ? 90 : 0, 0, 0]); } } for (var c = 0; c < 101; c++) { more(); } long[99999] = [135, 0, 0]; long[199999] = [-135, 0, 0]; long[1009999] = [-45, 0, 0];";
        let text = |s: &mut Script, src: &str| s.eval_src(src).expect("no loop limit").as_string().map(|t| t.to_std_string_escaped());
        assert_eq!(text(&mut s, &format!("{build} JSON.stringify(runSpan(long))")).as_deref(), Some("[-135,135]"));
        assert_eq!(text(&mut s, "JSON.stringify(runSpan([[10, 0, 0], [20, 0, 30]]))").as_deref(), Some("null"));
    }

    /// Only a stated `true` asks for the run, and a script that does not
    /// ask gets its properties unchanged.
    #[test]
    fn the_run_is_given_only_to_a_script_that_states_true() {
        let records = vec![mv(MoveKind::Feed, Some([10.0, 0.0, 0.0]))];
        for (text, want) in [
            ("rotaryRunAhead = true;", true),
            ("rotaryRunAhead = false;", false),
            ("rotaryRunAhead = \"true\";", false),
            ("rotaryRunAhead = 1;", false),
            ("// rotaryRunAhead = true;\ncapabilities = 1;", false),
        ] {
            let mut a = Ahead::of(&mut Script::load(text).expect("loads")).expect("reads");
            let Record::Move(rapid) = mv(MoveKind::Rapid, None) else { unreachable!() };
            let mut p = BTreeMap::new();
            a.extend(&mut p, &records, 0, 0);
            assert!(p.is_empty(), "{text}: no run before a rapid");
            a.saw(&rapid);
            a.extend(&mut p, &records, 0, 1);
            assert!(p.is_empty(), "{text}: no run on a later piece of the move");
            a.extend(&mut p, &records, 0, 0);
            assert_eq!(p.contains_key(PROP), want, "{text}");
        }
    }

    /// Of the shipped posts, the LinuxCNC post alone asks for the run.
    #[test]
    fn of_the_shipped_posts_only_linuxcnc_asks_for_the_run() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/posts");
        let mut asking = Vec::new();
        for entry in std::fs::read_dir(dir).expect("the posts folder") {
            let path = entry.expect("an entry").path();
            if path.extension().is_some_and(|e| e == "cps") {
                let text = std::fs::read_to_string(&path).expect("reads");
                if asked(&mut Script::load(&text).expect("loads")).expect("reads the flag") {
                    asking.push(path.file_name().expect("a name").to_string_lossy().into_owned());
                }
            }
        }
        assert_eq!(asking, ["linuxcnc.cps"]);
    }
}
