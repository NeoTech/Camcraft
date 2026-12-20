//! #6684: a spindle speed change inside an operation (the 3D Finish
//! boundary pass's own rpm). The dump writes a `SPINDLE` record before
//! the move a change sits on, the operation's own speed for a change
//! back, and refuses by name a change whose witness is off its move. The
//! Fanuc, LinuxCNC and Grbl posts write the S word with M3 and a G4 dwell
//! for the speed (the `spindleChangeDwell` option, 0 writes none); a post
//! without `onSpindleChange` refuses the operation by name.
//!
//! Provenance: RS-274 / ISO 6983 S and G4; the Fanuc (G4 P in ms),
//! LinuxCNC and Grbl (G4 P in seconds) references, behaviour only; our own
//! synthetic streams.
//!
//! Gate map: covers assets/posts/fanuc.cps, assets/posts/linuxcnc.cps,
//! assets/posts/grbl.cps (onSpindleChange), camcraft_post::post::cnc
//! (SPINDLE), camcraft_post::post::dump, camcraft_post::post::engine,
//! camcraft_post::post::spindle_change, camcraft_cl::cl::spindle.

use camcraft_post::cl::{Move, MoveKind, SpindleChange, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::post::cnc::{self, Record};
use camcraft_post::post::{dump, engine, Dump};
use serde_json::{Value, json};
use std::path::Path;

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)).expect("fixture")
}

/// One section at 3000 rpm whose boundary pass runs at 5000: the change
/// before the plunge and back before the second feed.
const STREAM: &str = "PARAM OperationName Finish\nPARAM SpindleSpeed 3000\nTOOL 1 BALL\nPARAM ClearancePlane 25000\nPARAM RetractPlane 12000\nSECTION\nRapid 0 0 5000\nSPINDLE 5000000\nPlunge 0 0 -1000 F300000\nFeed 10000 0 -1000 F250000\nSPINDLE 3000000\nFeed 10000 10000 -1000 F800000\nRapid 10000 10000 5000\nENDSECTION\n";

fn post(script: &str, options: &Value) -> engine::PostOutput {
    engine::run_with(&read(script), &json!(null), STREAM, options).expect("post")
}

/// The S and G4 blocks of the program, in order.
fn spindle_words(program: &str) -> Vec<&str> {
    program.lines().filter(|l| l.starts_with('S') || l.starts_with("G4 ")).collect()
}

#[test]
fn fanuc_writes_the_change_and_back_with_a_dwell_in_milliseconds() {
    let out = post("assets/posts/fanuc.cps", &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(spindle_words(&out.program), ["S3000 M3", "S5000 M3", "G4 P2000", "S3000 M3", "G4 P2000"], "{}", out.program);
    // The change stands before the plunge, the change back before the line.
    let lines: Vec<&str> = out.program.lines().collect();
    let at = |word: &str, from: usize| lines.iter().skip(from).position(|l| l.starts_with(word)).map(|i| i + from);
    let fast = at("S5000", 0).expect("the change");
    let plunge = lines.iter().skip(fast).position(|l| l.contains("Z-1")).map(|i| i + fast).expect("the plunge after the change");
    let back = at("S3000", fast).expect("the change back");
    assert!(fast < plunge && plunge < back, "{}", out.program);
}

#[test]
fn linuxcnc_and_grbl_dwell_in_seconds() {
    // LinuxCNC's retract to the control's own G28 position: a null machine states no safe Z.
    for (script, options) in [("assets/posts/linuxcnc.cps", json!({ "retractMode": "g28" })), ("assets/posts/grbl.cps", Value::Null)] {
        let out = post(script, &options);
        assert!(out.warnings.is_empty(), "{script}: {:?}", out.warnings);
        assert_eq!(spindle_words(&out.program), ["S3000 M3", "S5000 M3", "G4 P2", "S3000 M3", "G4 P2"], "{script}: {}", out.program);
    }
}

#[test]
fn a_zero_dwell_option_writes_no_g4() {
    let out = post("assets/posts/fanuc.cps", &json!({ "spindleChangeDwell": 0 }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(spindle_words(&out.program), ["S3000 M3", "S5000 M3", "S3000 M3"], "{}", out.program);
}

#[test]
fn a_post_without_the_hook_refuses_the_operation_by_name() {
    let out = post("assets/posts/haas.cps", &Value::Null);
    assert!(
        out.warnings.iter().any(|w| w.starts_with("operation Finish: changes the spindle speed to 5000 rpm") && w.contains("onSpindleChange")),
        "{:?}",
        out.warnings
    );
}

#[test]
fn the_record_reads_back_and_refuses_a_speed_that_is_not_one() {
    let recs = cnc::parse(STREAM).expect("stream");
    assert!(recs.contains(&Record::Spindle { rpm: 5000.0 }), "{recs:?}");
    assert_eq!(cnc::parse(&cnc::serialize(&recs)).expect("again"), recs, "the record round-trips");
    for bad in ["SPINDLE\n", "SPINDLE 0\n", "SPINDLE -5\n", "SPINDLE 5000000 7\n"] {
        assert!(cnc::parse(bad).is_err(), "{bad:?} is refused");
    }
}

fn path() -> Toolpath {
    let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let moves = vec![
        Move::new(MoveKind::Rapid, p(0.0, 5.0), p(0.0, 1.0), None),
        Move::new(MoveKind::Plunge, p(0.0, 1.0), p(0.0, -1.0), Some(300.0)),
        Move::new(MoveKind::Feed, p(0.0, -1.0), p(10.0, -1.0), Some(250.0)),
        Move::new(MoveKind::Feed, p(10.0, -1.0), p(20.0, -1.0), Some(800.0)),
    ];
    Toolpath::new(moves)
}

fn spindle_records(records: &[Record]) -> Vec<(usize, f64)> {
    // (the index of the next motion record, the rpm)
    let mut out = Vec::new();
    let mut moves = 0;
    for r in records {
        match r {
            Record::Move(_) => moves += 1,
            Record::Spindle { rpm } => out.push((moves, *rpm)),
            _ => {}
        }
    }
    out
}

#[test]
fn the_dump_writes_each_change_before_its_move_and_resolves_the_way_back() {
    let mut t = path();
    t.spindle = vec![
        SpindleChange::before(&t.moves, 1, Some(5000.0)).expect("a change"),
        SpindleChange::before(&t.moves, 3, None).expect("the way back"),
    ];
    let d = Dump { op_name: "Finish", rpm: 3000.0, ..Dump::default() };
    let records = dump(&t, &d);
    assert!(!records.iter().any(|r| matches!(r, Record::Warn { .. })), "{records:?}");
    assert_eq!(spindle_records(&records), [(1, 5000.0), (3, 3000.0)]);
}

#[test]
fn the_dump_refuses_a_change_off_its_move_by_name() {
    let mut t = path();
    let mut moved = SpindleChange::before(&t.moves, 1, Some(5000.0)).expect("a change");
    moved.at = 2; // the index shifted, the witness did not
    t.spindle = vec![moved];
    let d = Dump { op_name: "Finish", rpm: 3000.0, ..Dump::default() };
    let records = dump(&t, &d);
    assert!(spindle_records(&records).is_empty(), "{records:?}");
    assert!(
        records.iter().any(|r| matches!(r, Record::Warn { text, .. } if text == "operation Finish: its spindle speed changes do not sit on their moves - refused; generate it again")),
        "{records:?}"
    );
}
