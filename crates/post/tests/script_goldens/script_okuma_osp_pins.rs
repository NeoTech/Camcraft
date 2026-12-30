//! Additional Okuma OSP safety and mutation-coverage pins (#1964, #9963):
//! rapid split order (Z-first going up, XY-first going down), inch tap G94
//! precision (45/45 common UNC/UNF/metric threads) and pitch-error refusal,
//! spindle-stopped cut refusal, rapid-during-comp refusal, and post-stop
//! same-offset re-lift.
//!
//! Provenance: clean-room synthetic CL streams over ISO 6983 and the #1964
//! Okuma OSP dialect sheet.
//!
//! Gate map (#1964): covers assets/posts/okuma-osp.cps, camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CompSide, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

fn okuma_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/okuma-osp.cps")).expect("okuma-osp.cps")
}

fn vmc() -> Value {
    let text = std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).expect("3axis-vmc.mch");
    serde_json::from_str(&text).expect("parse 3axis-vmc")
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn run(mch: &Value, recs: &[Record], opts: &Value) -> engine::PostOutput {
    engine::run_with(&okuma_cps(), mch, &cnc::serialize(recs), opts).expect("okuma-osp runs")
}

#[test]
fn okuma_rapid_splits_z_up_first_and_xy_first_going_down() {
    let recs = vec![
        p("OperationName", json!("RapidOrder")),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(5000.0)),
        Record::Tool { number: 1, name: "FLAT 6MM".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 20.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, -5.0, Some(400.0)),
        // Combined rapid UP: Z10 must precede XY(30, 20).
        mv(MoveKind::Rapid, 30.0, 20.0, 10.0, None),
        // Combined rapid DOWN: XY(50, 40) must precede Z-2.
        mv(MoveKind::Rapid, 50.0, 40.0, -2.0, None),
        Record::Section { begin: false },
    ];
    let out = run(&vmc(), &recs, &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains("G01 X10. Y10. Z-5. F400.\nG00 Z10.\nG00 X30. Y20.\nG00 X50. Y40.\nG00 Z-2."),
        "rapid split order violated:\n{}",
        out.program
    );
}

#[test]
fn okuma_inch_taps_post_in_g94_and_pitch_error_refuses_with_hint() {
    let pitches_mm = [
        25.4 / 40.0, 25.4 / 32.0, 25.4 / 24.0, 25.4 / 20.0, 25.4 / 18.0,
        25.4 / 16.0, 25.4 / 13.0, 25.4 / 11.0,
        0.5, 0.7, 0.8, 1.0, 1.25, 1.5, 1.75,
    ];
    for pitch in pitches_mm {
        for rpm in [300.0_f64, 500.0, 800.0] {
            let recs = vec![
                p("OperationName", json!("InchTap")),
                p("ClearancePlane", json!(25.4)),
                p("SpindleSpeed", json!(rpm)),
                Record::Tool { number: 3, name: "TAP".into() },
                Record::Section { begin: true },
                mv(MoveKind::Rapid, 25.4, 25.4, 5.08, None),
                Record::Cycle(CycleRec {
                    kind: CycleKind::Tap, x: 25.4, y: 25.4, r_z: 5.08, bottom_z: -12.7,
                    entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(pitch * rpm),
                }),
                Record::Section { begin: false },
            ];
            let out = run(&vmc(), &recs, &json!({ "Units": "inch" }));
            assert!(out.warnings.is_empty(), "pitch={pitch} rpm={rpm}: {:?}", out.warnings);
            assert!(out.program.contains("G284 "), "pitch={pitch} rpm={rpm}:\n{}", out.program);
        }
    }

    // Rounding S10.4 -> S10 gives ~4% pitch error (> 0.01% limit) and must be refused.
    let bad_pitch = vec![
        p("OperationName", json!("BadPitch")),
        p("ClearancePlane", json!(15.0)),
        p("SpindleSpeed", json!(10.4)),
        Record::Tool { number: 3, name: "TAP".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Tap, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(10.4),
        }),
        Record::Section { begin: false },
    ];
    let bp = run(&vmc(), &bad_pitch, &Value::Null);
    assert!(bp.warnings.iter().any(|w| w.contains("0.01%") && w.contains("spindle speed")), "{:?}", bp.warnings);

    // Inch G95 rounding refusal names G94 workaround.
    let g95_inch = vec![
        p("OperationName", json!("G95Inch")),
        p("ClearancePlane", json!(25.4)),
        p("SpindleSpeed", json!(500.0)),
        Record::Tool { number: 3, name: "M3 TAP".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 25.4, 25.4, 5.08, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Tap, x: 25.4, y: 25.4, r_z: 5.08, bottom_z: -12.7,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(0.5 * 500.0),
        }),
        Record::Section { begin: false },
    ];
    let g95 = run(&vmc(), &g95_inch, &json!({ "Units": "inch", "tapFeedMode": "G95" }));
    assert!(g95.warnings.iter().any(|w| w.contains("0.01%") && w.contains("G94")), "{:?}", g95.warnings);
}

#[test]
fn okuma_refuses_stopped_spindle_cut_rapid_under_comp_and_relifts_after_stop_in_same_offset() {
    let no_spin = vec![
        p("OperationName", json!("NoSpin")),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(0.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 20.0, None),
        mv(MoveKind::Feed, 20.0, 10.0, -1.0, Some(300.0)),
        Record::Section { begin: false },
    ];
    let ns = run(&vmc(), &no_spin, &Value::Null);
    assert!(ns.warnings.iter().any(|w| w.contains("spindle stopped")), "{:?}", ns.warnings);
    assert!(!ns.program.contains("G01 "), "stopped spindle must not cut:\n{}", ns.program);

    let comp_rapid = vec![
        p("OperationName", json!("CompRapid")),
        p("ClearancePlane", json!(20.0)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        Record::Comp { side: Some(CompSide::Left), radius_mm: 3.0, wear: false },
        mv(MoveKind::Feed, 10.0, 0.0, -1.0, Some(400.0)),
        mv(MoveKind::Rapid, 20.0, 0.0, 5.0, None),
        Record::Section { begin: false },
    ];
    let cr = run(&vmc(), &comp_rapid, &Value::Null);
    assert!(cr.warnings.iter().any(|w| w.contains("cutter compensation is active")), "{:?}", cr.warnings);

    // #9963: same offset, same tool, after M00 or M01 must emit G15 H0 / G00 Z0. before XY.
    for (ask, stop_word) in [("stop", "M00"), ("optional-stop", "M01")] {
        let recs = vec![
            p("OperationName", json!("Op1")),
            p("WorkOffset", json!(1)),
            p("AfterOperation", json!(ask)),
            p("ClearancePlane", json!(20.0)),
            p("SpindleSpeed", json!(4000.0)),
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 20.0, None),
            mv(MoveKind::Feed, 20.0, 10.0, -1.0, Some(400.0)),
            Record::Section { begin: false },
            p("OperationName", json!("Op2")),
            p("WorkOffset", json!(1)),
            p("ClearancePlane", json!(20.0)),
            p("SpindleSpeed", json!(4000.0)),
            Record::Tool { number: 1, name: "T1".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 40.0, 10.0, 20.0, None),
            mv(MoveKind::Feed, 50.0, 10.0, -1.0, Some(400.0)),
            Record::Section { begin: false },
        ];
        let out = run(&vmc(), &recs, &Value::Null);
        assert!(out.warnings.is_empty(), "{ask}: {:?}", out.warnings);
        let after_stop = out.program.split_once(&format!("\n{stop_word}\n")).expect("stop present").1;
        let lift = after_stop.find("G15 H0\nG00 Z0.").unwrap_or_else(|| panic!("{ask}: no re-lift after {stop_word}:\n{}", out.program));
        let xy = after_stop.find("G00 X40. Y10.").unwrap_or_else(|| panic!("{ask}: no Op2 XY:\n{}", out.program));
        assert!(lift < xy, "{ask}: G15 H0 / G00 Z0. must precede Op2 XY:\n{}", out.program);
    }
}
