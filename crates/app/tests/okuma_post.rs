//! Okuma OSP 3-axis milling post (`assets/posts/okuma-osp.cps`) app-level
//! registration and OSP safety suite (issue #1964).
//!
//! Provenance: clean-room tests over Okuma OSP-P200M (ME33-018-R10),
//! OSP-E100M (ME33-015-R5), OSP-U100M (ME33-012-R2), OSP-P300M/P300S
//! Pocketbook (ME30-004-R1), Alarm List (LE37-006-R1), and ISO 6983.
//!
//! Gate map (#1964): covers assets/posts/okuma-osp.cps, app::posting
//! (BUILTINS, post_serves, builtin_post_text), camcraft_post::post::engine.

use camcraft_app::cl::{ArcPlane, MoveKind};
use camcraft_app::machine::{parse_mch, Kind};
use camcraft_app::post::cnc::{self, MoveRec, Record};
use camcraft_app::post::js::ProgramId;
use camcraft_app::post::{engine, machine};
use camcraft_app::posting;
use serde_json::{json, Value};
use std::path::Path;

const POST_NAME: &str = "Okuma OSP";

fn cps() -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/okuma-osp.cps");
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("okuma-osp.cps: {e}"))
}

fn vmc() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/3axis-vmc.mch");
    serde_json::from_str(&std::fs::read_to_string(&p).expect("read 3axis-vmc.mch")).expect("parse 3axis-vmc.mch")
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

fn run(mch: &Value, recs: &[Record], opts: &Value) -> engine::PostOutput {
    engine::run_with(&cps(), mch, &cnc::serialize(recs), opts).expect("okuma-osp runs")
}

fn simple_cut_recs(op: &str, tool: u32, wcs: Value, feed: f64) -> Vec<Record> {
    vec![
        p("SetupName", json!("Setup1")),
        p("OperationName", json!(op)),
        p("WorkOffset", wcs),
        p("ClearancePlane", json!(20.0)),
        p("RetractPlane", json!(10.0)),
        p("SpindleSpeed", json!(4000.0)),
        Record::Tool { number: tool, name: "10MM END MILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 20.0, 10.0, None),
        mv(MoveKind::Feed, 40.0, 20.0, -2.0, Some(feed)),
        mv(MoveKind::Rapid, 40.0, 20.0, 20.0, None),
        Record::Section { begin: false },
    ]
}

fn file_machine(model: &str, safe_retract: Option<f64>) -> Value {
    let mut z = json!({ "id": "col", "name": "Z", "type": "linear", "travel": { "min": -300.0, "max": 0.0 } });
    if let Some(sr) = safe_retract {
        z["safe_retract"] = json!(sr);
    }
    let text = json!({
        "general": { "model": model, "vendor": "Okuma", "kind": "mill" },
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } },
                { "id": "y", "name": "Y", "type": "linear", "travel": { "min": -200.0, "max": 200.0 } },
                z
            ] }]
        } }
    })
    .to_string();
    machine::mirror(&parse_mch(&text).expect("mch parses"))
}

#[test]
fn okuma_builtin_registration_manifest_and_extension() {
    assert!(posting::BUILTINS.iter().any(|(n, _)| *n == POST_NAME), "Okuma OSP in BUILTINS");
    assert!(posting::builtin_post_text(POST_NAME).is_ok(), "builtin_post_text resolves Okuma OSP");
    assert!(posting::post_serves(POST_NAME, Kind::Mill));
    assert!(posting::post_serves(POST_NAME, Kind::MillTurn));
    assert!(!posting::post_serves(POST_NAME, Kind::Lathe));
    assert!(!posting::post_serves(POST_NAME, Kind::Plasma));
    assert!(!posting::post_serves(POST_NAME, Kind::WireEdm));
    let script = cps();
    assert_eq!(engine::extension_of(&script).expect("extension"), "min");
    assert!(!script.contains("explains ="), "explains omitted (explain.rs hardcodes Fanuc G43/G49/G53)");
    assert!(!script.contains("probeAxisInversion ="), "probeAxisInversion omitted in slice 1");
}

#[test]
fn okuma_program_frame_o_word_tape_header_uppercase_comments_and_m30_no_g28() {
    let recs = simple_cut_recs("Face Pass (alpha); 123456789012345678901234567890", 1, json!(1), 600.0);
    let id = ProgramId { number: 42, numbered: true, comment: "lower case title".into(), notes: Vec::new() };
    let out = engine::run_program_with(&cps(), &vmc(), &cnc::serialize(&recs), &Value::Null, &id).expect("posts");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    assert_eq!(lines[0], "O0042", "O name alone in its block:\n{}", out.program);
    assert_eq!(lines.last().copied(), Some("M30"), "M30 program end:\n{}", out.program);
    assert!(!out.program.contains("G28") && !out.program.contains("G43") && !out.program.contains('%'), "{}", out.program);
    assert!(out.program.contains("(LOWER CASE TITLE)"), "comments uppercased:\n{}", out.program);
    for line in &lines {
        assert!(line.len() <= 158, "block exceeds 158 chars: {line}");
        assert!(line.bytes().all(|b| (0x20..=0x5F).contains(&b)), "non-OSP char in {line:?}");
        if !line.starts_with('(') {
            assert!(line.split_whitespace().filter(|w| w.starts_with('M')).count() <= 1, "one M per block: {line}");
        }
    }

    let tape = engine::run_program_with(
        &cps(), &vmc(), &cnc::serialize(&recs),
        &json!({ "writeTapeHeader": true, "tapeFileName": "part100", "programEnd": "M02" }), &id,
    ).expect("tape posts");
    assert!(tape.warnings.is_empty(), "{:?}", tape.warnings);
    let tlines: Vec<&str> = tape.program.lines().collect();
    assert_eq!((tlines[0], tlines[1]), ("$PART100.MIN%", "O0042"), "{}", tape.program);
    assert_eq!((tlines[tlines.len() - 2], tlines[tlines.len() - 1]), ("M02", "%"), "{}", tape.program);

    let bad_tape = run(&vmc(), &recs, &json!({ "writeTapeHeader": true, "tapeFileName": "9BAD" }));
    assert!(bad_tape.warnings.iter().any(|w| w.contains("tape file name stem")), "{:?}", bad_tape.warnings);

    let bad_id = ProgramId { number: 10000, numbered: true, comment: String::new(), notes: Vec::new() };
    let err = engine::run_program_with(&cps(), &vmc(), &cnc::serialize(&recs), &Value::Null, &bad_id).expect_err("O10000");
    assert!(err.to_string().contains("O0001-O9999"), "{err}");
}

#[test]
fn okuma_units_write_unit_code_decimal_points_end_units_and_low_mm_feed() {
    let mm = run(&vmc(), &simple_cut_recs("Units", 1, json!(1), 0.419), &Value::Null);
    assert!(mm.warnings.is_empty(), "{:?}", mm.warnings);
    assert!(mm.program.contains("\nG21\n") && mm.program.contains("F0.419"), "{}", mm.program);

    let recs = simple_cut_recs("UnitsIn", 1, json!(1), 254.0);
    let inch = run(&vmc(), &recs, &json!({ "Units": "inch" }));
    assert!(inch.warnings.is_empty(), "{:?}", inch.warnings);
    assert!(inch.program.contains("\nG20\n") && !inch.program.contains("\nG21\n") && inch.program.contains("F10."), "{}", inch.program);

    let no_unit = run(&vmc(), &recs, &json!({ "writeUnitCode": false }));
    assert!(no_unit.warnings.is_empty(), "{:?}", no_unit.warnings);
    assert!(!no_unit.program.contains("\nG21\n") && no_unit.program.contains("CHECK CONTROL UNIT PARAMETER"), "{}", no_unit.program);

    let end_note = run(&vmc(), &recs, &json!({ "EndUnits": "inch" }));
    assert!(end_note.warnings.is_empty(), "{:?}", end_note.warnings);
    assert!(!end_note.program.contains("\nG20\n") && end_note.program.contains("END UNITS NOT WRITTEN"), "{}", end_note.program);

    for line in mm.program.lines().filter(|l| !l.starts_with('(')) {
        for word in line.split_whitespace() {
            let first = word.chars().next().unwrap_or(' ');
            if matches!(first, 'X' | 'Y' | 'Z' | 'I' | 'J' | 'K' | 'R' | 'Q' | 'F') {
                assert!(word.contains('.'), "missing decimal point on {word} in `{line}`");
            } else if matches!(first, 'O' | 'N' | 'G' | 'M' | 'S' | 'T' | 'H' | 'D') {
                assert!(!word.contains('.'), "unexpected decimal point on {word} in `{line}`");
            }
        }
    }
}

#[test]
fn okuma_work_offsets_g15_h1_to_h6_extended_limits_and_refusals() {
    let mut recs = vec![
        p("SpindleSpeed", json!(3000.0)),
        p("ClearancePlane", json!(15.0)),
        Record::Tool { number: 1, name: "T1".into() },
    ];
    for w in ["G54", "G55", "G56", "G57", "G58", "G59"] {
        recs.push(p("WorkOffset", json!(w)));
        recs.push(Record::Section { begin: true });
        recs.push(mv(MoveKind::Rapid, 0.0, 0.0, 15.0, None));
        recs.push(Record::Section { begin: false });
    }
    let out = run(&vmc(), &recs, &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    for h in 1..=6 {
        assert!(out.program.contains(&format!("\nG15 H{h}\n")), "missing G15 H{h}:\n{}", out.program);
    }
    for line in out.program.lines().filter(|l| !l.starts_with('(')) {
        for bad in ["G54", "G55", "G57", "G58", "G59"] {
            assert!(!line.split_whitespace().any(|w| w == bad), "never write {bad} as WCS:\n{}", out.program);
        }
        if line.split_whitespace().any(|w| w == "G56") {
            assert!(line.contains(" H1"), "G56 is Z tool length offset only:\n{line}");
        }
    }

    let bad = run(&vmc(), &simple_cut_recs("BadWcs", 1, json!("G53"), 400.0), &Value::Null);
    assert!(bad.warnings.iter().any(|w| w.contains("G53") && w.contains("not a work offset number")), "{:?}", bad.warnings);

    let over_std = run(&vmc(), &simple_cut_recs("ExtWcs", 1, json!(25), 400.0), &Value::Null);
    assert!(over_std.warnings.iter().any(|w| w.contains("extended work-offset option")), "{:?}", over_std.warnings);

    let mut ext_mch = vmc();
    ext_mch["controller"] = json!({ "work_offset_max": 100 });
    let ok_ext = run(&ext_mch, &simple_cut_recs("H50", 1, json!(50), 400.0), &Value::Null);
    assert!(ok_ext.warnings.is_empty() && ok_ext.program.contains("\nG15 H50\n"), "{:?}\n{}", ok_ext.warnings, ok_ext.program);

    let mut ext_200 = vmc();
    ext_200["controller"] = json!({ "work_offset_max": 200 });
    let u100_over = run(&ext_200, &simple_cut_recs("U100Over", 1, json!(101), 400.0), &json!({ "control": "u100m" }));
    assert!(u100_over.warnings.iter().any(|w| w.contains("OSP-U100M") && w.contains("100")), "{:?}", u100_over.warnings);
}

#[test]
fn okuma_length_offset_g56_safe_retract_no_g53_z_and_missing_safe_retract_refusal() {
    let m_with_z = file_machine("OKUMA GENOS", Some(-5.0));
    let out = run(&m_with_z, &simple_cut_recs("Retract", 3, json!(1), 500.0), &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G00 G56 Z20. H3") && out.program.contains("\nG53\n"), "{}", out.program);
    assert!(out.program.contains("G15 H0\nG00 Z-5."), "honors machine.safeRetractZ:\n{}", out.program);
    assert!(!out.program.contains("GENERIC VMC SAFE_RETRACT"), "real named machine has no generic-VMC warning:\n{}", out.program);
    for line in out.program.lines() {
        let ws: Vec<&str> = line.split_whitespace().collect();
        assert!(!(ws.contains(&"G53") && ws.iter().any(|w| w.starts_with('Z'))), "never emit G53 Z on one block: {line}");
    }

    let m_no_z = file_machine("OKUMA NO SAFE Z", None);
    let refused = run(&m_no_z, &simple_cut_recs("NoSafeZ", 3, json!(1), 500.0), &Value::Null);
    assert!(refused.warnings.iter().any(|w| w.contains("OKUMA NO SAFE Z") && w.contains("does not state its safe Z retract")), "{:?}", refused.warnings);

    // Unnamed / absent machine is also refused (machine Z0 is builder-defined on OSP).
    let no_mch = run(&Value::Null, &simple_cut_recs("NoMch", 3, json!(1), 500.0), &Value::Null);
    assert!(
        no_mch.warnings.iter().any(|w| w.contains("no safe Z retract is stated") && !w.contains("machine no machine")),
        "{:?}",
        no_mch.warnings
    );

    // G30 lifts to ClearancePlane first when below it, then cancels length and calls G30 Pn.
    let mut deep_end = simple_cut_recs("G30Home", 3, json!(1), 500.0);
    deep_end.remove(deep_end.len() - 2); // end section at cut Z-2 (below ClearancePlane 20)
    let g30 = run(&m_no_z, &deep_end, &json!({ "safeRetract": "G30", "homePosition": 2 }));
    assert!(g30.warnings.is_empty() && g30.program.contains("G00 Z20.\nG53\nG30 P2"), "{:?}\n{}", g30.warnings, g30.program);

    // Machine controller.identity.model enforces U100M / E100M H50 limit automatically, and mismatches refuse.
    for (model, label) in [("OSP-U100M", "OSP-U100M"), ("OSP-E100M", "OSP-E100M")] {
        let mut m = vmc();
        m["controller"] = json!({ "identity": { "model": model, "nc_software": "1.0" } });
        let h60 = run(&m, &simple_cut_recs("H60", 60, json!(1), 500.0), &Value::Null);
        assert!(h60.warnings.iter().any(|w| w.contains(label) && w.contains("50")), "{model}: {:?}", h60.warnings);
    }
    let mut u100_m = vmc();
    u100_m["controller"] = json!({ "identity": { "model": "OSP-U100M", "nc_software": "1.0" } });
    let mismatch = run(&u100_m, &simple_cut_recs("Mismatch", 1, json!(1), 500.0), &json!({ "control": "p200m" }));
    assert!(mismatch.warnings.iter().any(|w| w.contains("does not match") && w.contains("OSP-U100M")), "{:?}", mismatch.warnings);
}

#[test]
fn okuma_same_tool_dedup_vtlcn_guard_and_coolant_defaults() {
    let mut two_same = simple_cut_recs("Op1", 4, json!(1), 500.0);
    two_same.extend(simple_cut_recs("Op2", 4, json!(1), 600.0));
    let out = run(&vmc(), &two_same, &Value::Null);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(out.program.matches("T4 M06").count(), 1, "skip duplicate T4 M06:\n{}", out.program);
    assert_eq!(out.program.matches("G56 Z20. H4").count(), 2, "re-apply G56 H4:\n{}", out.program);
    assert!(!out.program.contains("VTLCN"), "guard off by default:\n{}", out.program);

    let mut ut2_mch = vmc();
    ut2_mch["controller"] = json!({ "identity": { "model": "OSP-P300M", "nc_software": "1.0", "installed_options": ["User Task 2"] } });
    let guarded = run(&ut2_mch, &two_same, &json!({ "sameToolGuard": true }));
    assert!(guarded.warnings.is_empty() && guarded.program.contains("IF [VTLCN EQ 4] NS1\nT4 M06\nNS1 "), "{}", guarded.program);

    let unknown_ut2 = run(&vmc(), &two_same, &json!({ "sameToolGuard": true }));
    assert!(unknown_ut2.warnings.iter().any(|w| w.contains("User Task 2")), "{:?}", unknown_ut2.warnings);
    assert!(!unknown_ut2.program.contains("G01 "), "refused section must emit no cut:\n{}", unknown_ut2.program);

    let method_s = run(&ut2_mch, &two_same, &json!({ "sameToolGuard": true, "operationMethod": "S" }));
    assert!(method_s.warnings.iter().any(|w| w.contains("operation method S")), "{:?}", method_s.warnings);

    let mut no_ut2 = vmc();
    no_ut2["controller"] = json!({ "identity": { "model": "OSP-P300M", "nc_software": "1.0", "installed_options": ["helical"] } });
    let ut2_ref = run(&no_ut2, &two_same, &json!({ "sameToolGuard": true }));
    assert!(ut2_ref.warnings.iter().any(|w| w.contains("User Task 2")), "{:?}", ut2_ref.warnings);

    // #9793: a refused second section must emit no cuts under Section 1's loaded tool.
    let mut sec1_ok_sec2_bad = simple_cut_recs("Ok1", 4, json!(1), 500.0);
    sec1_ok_sec2_bad.extend(simple_cut_recs("BadTool2", 101, json!(1), 600.0));
    let s2_ref = run(&vmc(), &sec1_ok_sec2_bad, &Value::Null);
    assert!(s2_ref.warnings.iter().any(|w| w.contains("H101")), "{:?}", s2_ref.warnings);
    assert_eq!(s2_ref.program.matches("G01 ").count(), 1, "refused Section 2 must not cut under T4:\n{}", s2_ref.program);

    // SetupChange + AfterOperation: home must still emit M00 after retract and setup note.
    let mut setup_home = simple_cut_recs("Setup1Op", 1, json!(1), 500.0);
    setup_home.insert(2, p("SetupChange", json!("Setup2")));
    setup_home.insert(3, p("AfterOperation", json!("home")));
    setup_home.extend(simple_cut_recs("Setup2Op", 1, json!(2), 500.0));
    let sh = run(&vmc(), &setup_home, &Value::Null);
    assert!(sh.warnings.is_empty(), "{:?}", sh.warnings);
    assert!(sh.program.contains("(SETUP CHANGE - NEXT: SETUP2)\nM00\n"), "SetupChange+home must emit M00:\n{}", sh.program);

    let make = |ask: &str| {
        let mut r = simple_cut_recs("Cool", 1, json!(1), 500.0);
        r.insert(2, p("Coolant", json!(ask)));
        r
    };
    let m_defaults = json!({ "safeRetractZ": 0.0 });
    for (ask, want) in [("flood", "M08"), ("mist", "M07"), ("through-tool", "M51"), ("air", "M59")] {
        let c = run(&m_defaults, &make(ask), &Value::Null);
        assert!(c.warnings.is_empty() && c.program.contains(&format!("\n{want}\n")) && c.program.contains("\nM09\n"), "{ask}:\n{}", c.program);
    }
    let dry = run(&m_defaults, &make("off"), &Value::Null);
    assert!(dry.warnings.is_empty() && !dry.program.contains("M08") && !dry.program.contains("M09"), "{}", dry.program);

    let m_custom = json!({
        "name": "OKUMA CUSTOM", "safeRetractZ": 0.0,
        "coolants": [{ "name": "Flood", "mCode": "M08" }, { "name": "Through-spindle", "mCode": "M50" }]
    });
    let tsc = run(&m_custom, &make("through-tool"), &Value::Null);
    assert!(tsc.warnings.is_empty() && tsc.program.contains("\nM50\n"), "{:?}\n{}", tsc.warnings, tsc.program);
    let no_air = run(&m_custom, &make("air"), &Value::Null);
    assert!(no_air.warnings.iter().any(|w| w.contains("no air coolant code")), "{:?}", no_air.warnings);
}
