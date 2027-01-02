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
            let tap_line = out.program.lines().find(|l| l.starts_with("G284 ")).unwrap_or_else(|| {
                panic!("pitch={pitch} rpm={rpm}: missing G284:\n{}", out.program)
            });
            let raw_f = format!("{:.4}", (pitch * rpm) / 25.4);
            let want_f = format!("F{}", raw_f.trim_end_matches('0'));
            assert!(
                tap_line.split_whitespace().any(|w| w == want_f),
                "pitch={pitch} rpm={rpm}: expected exact {want_f} on `{tap_line}`"
            );
            if (pitch - 0.5).abs() < 1e-9 && (rpm - 500.0).abs() < 1e-9 {
                assert!(tap_line.contains(" F9.8425 "), "M3x0.5@500rpm must write 4-decimal F9.8425: `{tap_line}`");
            }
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

#[test]
fn okuma_warns_on_m51_and_generic_vmc_and_uses_method_b_guard_labels() {
    let section = |op: &str, tool: u32, coolant: &str| {
        vec![
            p("OperationName", json!(op)),
            p("Coolant", json!(coolant)),
            p("ClearancePlane", json!(20.0)),
            p("SpindleSpeed", json!(4000.0)),
            Record::Tool { number: tool, name: "T".into() },
            Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 10.0, 20.0, None),
            mv(MoveKind::Feed, 20.0, 10.0, -1.0, Some(400.0)),
            Record::Section { begin: false },
        ]
    };

    // Generic VMC template warns in G15H0 mode, stays silent in G30 mode and on real named machines.
    let vmc_out = run(&vmc(), &section("VmcOp", 1, "flood"), &Value::Null);
    assert!(vmc_out.warnings.is_empty(), "{:?}", vmc_out.warnings);
    assert!(
        vmc_out.program.contains("(WARNING GENERIC VMC SAFE_RETRACT Z0 - MACHINE ZERO IS PER MACHINE, SET REAL SAFE_RETRACT BEFORE RUNNING)"),
        "generic VMC must carry safe_retract Z0 warning comment:\n{}",
        vmc_out.program
    );
    let vmc_g30 = run(&vmc(), &section("VmcG30", 1, "flood"), &json!({ "safeRetract": "G30" }));
    assert!(vmc_g30.warnings.is_empty() && !vmc_g30.program.contains("GENERIC VMC SAFE_RETRACT"), "{}", vmc_g30.program);

    // Same generic name with a real non-zero safe_retract Z stays silent (pins Z == 0 check).
    let mut vmc_real_z = vmc();
    vmc_real_z["safeRetractZ"] = json!(-10.0);
    let vmc_nz = run(&vmc_real_z, &section("VmcRealZ", 1, "flood"), &Value::Null);
    assert!(vmc_nz.warnings.is_empty(), "{:?}", vmc_nz.warnings);
    assert!(!vmc_nz.program.contains("GENERIC VMC SAFE_RETRACT"), "non-zero safe_retract must not warn:\n{}", vmc_nz.program);
    assert!(vmc_nz.program.contains("G15 H0\nG00 Z-10."), "{}", vmc_nz.program);

    let real_mch = json!({
        "name": "OKUMA MILL",
        "safeRetractZ": 0.0,
        "controller": { "identity": { "model": "OSP-P300M", "nc_software": "1.0", "installed_options": ["User Task 2"] } }
    });
    let real_flood = run(&real_mch, &section("RealFlood", 1, "flood"), &Value::Null);
    assert!(real_flood.warnings.is_empty(), "{:?}", real_flood.warnings);
    assert!(!real_flood.program.contains("GENERIC VMC SAFE_RETRACT"), "{}", real_flood.program);
    assert!(!real_flood.program.contains("THROUGH-SPINDLE COOLANT"), "{}", real_flood.program);

    // Through-spindle coolant emits one taper-cleaning warning before M51, even across two sections.
    let mut two_tsc = section("Tsc1", 4, "through-tool");
    two_tsc.extend(section("Tsc2", 7, "through-tool"));
    let tsc_out = run(&real_mch, &two_tsc, &json!({ "sameToolGuard": true }));
    assert!(tsc_out.warnings.is_empty(), "{:?}", tsc_out.warnings);
    let warn_line = "(WARNING M51 THROUGH-SPINDLE COOLANT - RUN CLEANING AIR SUCH AS M339 FOR 15 S BEFORE M06 TO PROTECT TAPER)";
    assert_eq!(tsc_out.program.matches(warn_line).count(), 1, "warn once for M51:\n{}", tsc_out.program);
    let warn_pos = tsc_out.program.find(warn_line).expect("M51 warning");
    let m51_pos = tsc_out.program.find("\nM51\n").expect("M51 code");
    assert!(warn_pos < m51_pos, "M51 warning must precede M51:\n{}", tsc_out.program);

    // Pin both halves of the through-spindle warning trigger:
    // (a) custom machine code M88 for through-spindle (pins the ask-kind check)
    let custom_tsc_mch = json!({
        "name": "OKUMA CUSTOM TSC",
        "safeRetractZ": -5.0,
        "coolants": [{ "name": "Through-spindle", "mCode": "M88" }]
    });
    let m88_out = run(&custom_tsc_mch, &section("CustomTsc", 1, "through-tool"), &Value::Null);
    assert!(m88_out.warnings.is_empty(), "{:?}", m88_out.warnings);
    let m88_warn = "(WARNING M88 THROUGH-SPINDLE COOLANT - RUN CLEANING AIR SUCH AS M339 FOR 15 S BEFORE M06 TO PROTECT TAPER)";
    assert!(
        m88_out.program.contains(m88_warn) && m88_out.program.contains("\nM88\n"),
        "custom through-spindle code M88 must carry taper warning:\n{}",
        m88_out.program
    );
    // (b) flood ask mapped to M51 (pins the M51 code check independently of the ask name)
    let flood_m51_mch = json!({
        "name": "OKUMA M51 MAP",
        "safeRetractZ": -5.0,
        "coolants": [{ "name": "Flood", "mCode": "M51" }]
    });
    let m51_flood = run(&flood_m51_mch, &section("FloodM51", 1, "flood"), &Value::Null);
    assert!(m51_flood.warnings.is_empty(), "{:?}", m51_flood.warnings);
    assert!(
        m51_flood.program.contains(warn_line) && m51_flood.program.contains("\nM51\n"),
        "M51 emitted via flood mapping must still carry taper warning:\n{}",
        m51_flood.program
    );

    // Same-tool guard uses letter-prefixed Method-B compatible labels (NS1, NS2, <= 4 chars after N).
    assert!(
        tsc_out.program.contains("IF [VTLCN EQ 4] NS1\nT4 M06\nNS1 G17 G40 G80 G90 G94")
            && tsc_out.program.contains("IF [VTLCN EQ 7] NS2\nT7 M06\nNS2 G17 G40 G80 G90 G94")
            && !tsc_out.program.contains("N9001"),
        "Method-B letter-prefixed guard labels expected:\n{}",
        tsc_out.program
    );

    // Pin the NS999 4-character sequence-name limit: 999 tool changes post NS1..NS999; the 1,000th refuses.
    let mut many = vec![p("ClearancePlane", json!(20.0)), p("SpindleSpeed", json!(4000.0))];
    for i in 0..1000_u32 {
        let tool = (i % 2) + 1;
        many.push(Record::Tool { number: tool, name: "T".into() });
        many.push(Record::Section { begin: true });
        many.push(mv(MoveKind::Rapid, 10.0, 10.0, 20.0, None));
        many.push(Record::Section { begin: false });
    }
    let over = run(&real_mch, &many, &json!({ "sameToolGuard": true }));
    assert!(
        over.warnings.iter().any(|w| w.contains("NS999") && w.contains("4-character sequence name limit")),
        "1,000th guard label must refuse at NS999: {:?}",
        over.warnings
    );
    assert!(over.program.contains("NS999 ") && !over.program.contains("NS1000"), "NS1..NS999 posted, no NS1000");

    // G30 option text warns about both axis order 0 and travel limits.
    let script = okuma_cps();
    assert!(
        script.contains("order 0 skips") && script.contains("move past travel limits"),
        "G30 option descriptions must state both axis-order-0 and travel-limit hazards"
    );
}
