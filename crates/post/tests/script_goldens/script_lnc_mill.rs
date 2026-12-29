//! The `lnc-mill.cps` script suite (#7094): the recorded edge-case streams,
//! a whole program as a golden, and the LNC words and refusals.
//!
//! Provenance: our own tests; the facts are the maker's manuals cited in the
//! script's header (PM16, PM04, OM, AM).
//!
//! Gate map (#7094): covers assets/posts/lnc-mill.cps, camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::post::engine;
use serde_json::{Value, json};

post_suite!("lnc-mill.cps");

const HEAD: &str = "PARAM ClearancePlane 50\nPARAM RetractPlane 5\nPARAM WorkOffset 1\nPARAM SpindleSpeed 3000\n";
const CUT: &str = "Rapid X 0 Y 0 Z 5000\nFeed X 0 Y 0 Z -1000 F 200000\nFeed X 20000 Y 0 Z -1000 F 600000\nRapid X 20000 Y 0 Z 5000\n";

fn machine() -> Value {
    json!({
        "name": "LNC TEST MILL", "spindleMax": 12000, "safeRetractZ": 0,
        "kinematics": { "static": { "axes": [
            { "letter": "X", "travel": [-500, 0] }, { "letter": "Y", "travel": [-400, 0] }, { "letter": "Z", "travel": [-400, 0] },
        ] } },
        "coolants": [{ "name": "Flood", "mCode": "M08" }, { "name": "Through-spindle", "mCode": "M88" }],
    })
}

/// One operation with tool `n`: `extra` PARAMs, then `body`.
fn op(n: u32, extra: &str, body: &str) -> String {
    format!("PARAM OperationName Op{n}\n{HEAD}{extra}TOOL {n} TOOL {n}\nSECTION\n{body}ENDSECTION\n")
}

fn run_on(mch: &Value, stream: &str, options: &Value) -> Result<engine::PostOutput, String> {
    let cps = std::fs::read_to_string(recorded::repo().join("assets/posts/lnc-mill.cps")).expect("read lnc-mill.cps");
    engine::run_with(&cps, mch, stream, options).map_err(|e| e.to_string())
}

fn posted(stream: &str, options: &Value) -> String {
    let out = run_on(&machine(), stream, options).expect("the post runs");
    assert!(out.warnings.is_empty(), "no refusal expected: {:?}\n{}", out.warnings, out.program);
    out.program
}

fn refused(stream: &str, options: &Value, why: &str) {
    match run_on(&machine(), stream, options) {
        Err(e) => assert!(e.contains(why), "refused for {why:?}, got: {e}"),
        Ok(out) => assert!(out.warnings.iter().any(|w| w.contains(why)), "refused for {why:?}, got {:?}\n{}", out.warnings, out.program),
    }
}

/// `lines` stand in `program` one after the other.
fn in_order(program: &str, lines: &[&str]) {
    assert!(program.contains(&lines.join("\n")), "want\n{}\nin\n{program}", lines.join("\n"));
}

#[test]
fn a_whole_program_is_the_golden() {
    let drill = "Rapid X 10000 Y 10000 Z 5000\nRapid X 10000 Y 10000 Z 2000\nCYCLE DEEP X 10000 Y 10000 Z -12000 R 2000 Q 4000 P 0 F 150000\nRapid X 10000 Y 10000 Z 5000\n";
    let stream = op(1, "", CUT) + &op(2, "PARAM Coolant through-tool\n", drill);
    let text = posted(&stream, &json!({ "safeRetract": "G53", "parkXY": "-250,0" }));
    recorded::compare("lnc-mill.cps", "whole_program", "nc", &text);
}

#[test]
fn each_section_turns_the_length_offset_on_again_and_keeps_a_loaded_tool() {
    let text = posted(&(op(3, "", CUT) + &op(3, "", CUT)), &Value::Null);
    assert_eq!(text.matches("T03 M06").count(), 1, "the loaded tool is not changed again:\n{text}");
    assert_eq!(text.matches("G00 G43 H03 Z50.").count(), 2, "G53 cancelled the offset, so it comes on again:\n{text}");
    in_order(&text, &["M05", "(OPERATION: Op3 - G54)", "G90 G53 G00 Z0.", "G90 G17 G94 G54 G40 G49 G80", "S3000 M03", "M08", "G00 X0. Y0.", "G00 G43 H03 Z50.", "G00 Z5."]);
}

#[test]
fn a_rapid_never_moves_z_with_x_or_y() {
    let body = CUT.to_owned() + "Rapid X 40000 Y 9000 Z 30000\nRapid X 0 Y 0 Z 5000\n";
    let text = posted(&op(1, "", &body), &Value::Null);
    in_order(&text, &["G00 Z30.", "G00 X40. Y9.", "G00 X0. Y0.", "G00 Z5."]);
    for l in text.lines().filter(|l| l.contains("G00")) {
        assert!(!(l.contains(" Z") && (l.contains(" X") || l.contains(" Y"))), "{l}\n{text}");
    }
}

#[test]
fn g53_states_g90_and_the_end_position_is_checked() {
    let g53 = json!({ "parkXY": "-250, 0" });
    let text = posted(&op(1, "", CUT), &g53);
    in_order(&text, &["M05", "G90 G53 G00 Z0.", "G90 G53 G00 X-250. Y0.", "M30", "%"]);
    refused(&op(1, "", CUT), &json!({ "parkXY": "-250" }), "is not 'X,Y'");
    refused(&op(1, "", CUT), &json!({ "parkXY": "-900,0" }), "outside the machine's X travel");
    let mut m = machine();
    m.as_object_mut().expect("object").remove("safeRetractZ");
    // No safe Z stated: never a guessed G53 height.
    for (mch, options) in [(&m, json!({})), (&machine(), json!({ "safeRetract": "G28" }))] {
        let out = run_on(mch, &op(1, "", CUT), &options).expect("runs");
        assert!(out.warnings.is_empty() && !out.program.contains("G53"), "{:?}\n{}", out.warnings, out.program);
        in_order(&out.program, &["M05", "G91 G28 Z0.", "G90", "G91 G28 X0. Y0.", "G90", "M30"]);
    }
}

#[test]
fn tapping_is_g84_alone_and_m29_is_an_option_closed_by_m28() {
    let tap = "Rapid X 0 Y 0 Z 5000\nCYCLE TAP X 0 Y 0 Z -10000 R 5000 Q 0 P 0 F 4500000\nRapid X 0 Y 0 Z 5000\nRapid X 9000 Y 0 Z 5000\nCYCLE TAP X 9000 Y 0 Z -10000 R 5000 Q 0 P 0 F 4500000\nRapid X 9000 Y 0 Z 6000\n";
    let alone = posted(&op(1, "", tap), &Value::Null);
    in_order(&alone, &["G00 Z5.", "G99 G84 X0. Y0. Z-10. R5. P0 F4500."]);
    assert!(!alone.contains("M29") && !alone.contains("M28"), "{alone}");
    let m29 = json!({ "rigidTapM29": true });
    let text = posted(&op(1, "", tap), &m29);
    in_order(&text, &["M29 S3000", "G99 G84 X0. Y0. Z-10. R5. P0 F4500."]);
    assert_eq!(text.matches("M29").count(), text.matches("M28\nG80").count(), "each M29 is closed:\n{text}");
    let peck = tap.replace("Q 0", "Q 2000");
    assert!(posted(&op(1, "", &peck), &m29).contains("R5. P0 Q2. F4500."));
    refused(&op(1, "", &peck), &Value::Null, "chip-break peck");
    refused(&op(1, "PARAM MillSpindle reverse\n", tap), &Value::Null, "restarts the spindle forward");
}

#[test]
fn a_full_circle_is_two_half_circles_and_an_arc_off_its_circle_is_refused() {
    let to = "Rapid X 10000 Y 0 Z 5000\nFeed X 10000 Y 0 Z -1000 F 200000\n";
    let text = posted(&op(1, "", &format!("{to}Arc CCW X 10000 Y 0 Z -1000 F 600000 I 0 J 0\n")), &Value::Null);
    in_order(&text, &["G03 X-10. Y0. Z-1. I-10. J0. F600.", "G03 X10. Y0. Z-1. I10. J0. F600."]);
    refused(&op(1, "", &format!("{to}Arc CCW X 0 Y 10020 Z -1000 F 600000 I 0 J 0\n")), &Value::Null, "off its circle");
}

#[test]
fn the_machine_file_states_the_arc_limit_of_the_control() {
    // The written end is 0.003 mm off the circle.
    let arc = "Rapid X 10000 Y 0 Z 5000\nFeed X 10000 Y 0 Z -1000 F 200000\nArc CCW X 0 Y 10003 Z -1000 F 600000 I 0 J 0\nRapid X 0 Y 10003 Z 5000\n";
    let with = |limit: Value| {
        let mut m = machine();
        m["arcTolerance"] = limit;
        run_on(&m, &op(1, "", arc), &Value::Null)
    };
    for limit in [Value::Null, json!(0.004)] {
        let out = with(limit).expect("within the limit");
        assert!(out.warnings.is_empty() && out.program.contains("G03 X0. Y10.003 Z-1. I-10. J0."), "{}", out.program);
    }
    let said = match with(json!(0.002)) {
        Err(e) => e,
        Ok(out) => out.warnings.join("\n"),
    };
    assert!(said.contains("above 0.002 mm (parameter 50048)"), "{said}");
}

#[test]
fn wear_compensation_writes_the_tool_number_as_d() {
    let body = "Rapid X 0 Y -9000 Z 5000\nFeed X 0 Y -9000 Z -1000 F 200000\nCOMP LEFT 3000 WEAR\nFeed X 0 Y 0 Z -1000 F 600000\nFeed X 20000 Y 0 Z -1000 F 600000\nCOMP OFF\nFeed X 20000 Y -9000 Z -1000 F 600000\n";
    let text = posted(&op(12, "", body), &Value::Null);
    in_order(&text, &["(WEAR COMP - D12 HOLDS THE WEAR DELTA ONLY, NOT THE TOOL RADIUS)", "G01 G41 X0. Y0. Z-1. D12 F600."]);
    assert!(text.contains("G01 G40 X20. Y-9. Z-1. F600."), "{text}");
}

#[test]
fn extended_work_offsets_need_the_machine_to_state_them() {
    let ext = op(1, "PARAM WorkOffset 8\n", CUT);
    refused(&ext, &Value::Null, "controller.work_offset_max");
    let mut m = machine();
    m["workOffsetMax"] = json!(106);
    let out = run_on(&m, &ext, &Value::Null).expect("runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    in_order(&out.program, &["G90 G17 G94 G40 G49 G80", "G54P2"]);
}

#[test]
fn what_this_control_cannot_be_asked_is_refused_by_name() {
    let none = Value::Null;
    let cycle = |c: &str| op(1, "", &format!("Rapid X 0 Y 0 Z 5000\nCYCLE {c}\n"));
    refused(&op(1, "", "Rapid X 0 Y 0 Z 5000 A 90000\n"), &none, "states no single A rotary about X");
    refused(&op(1, "PARAM ToolKind touch probe\n", CUT), &none, "writes no probing");
    refused(&op(120, "", CUT), &none, "run from 1 to 99");
    refused(&op(1, "PARAM Coolant mist\n", CUT), &none, "no mist coolant code");
    refused(&op(1, "PARAM SpindleSpeed 0\n", CUT), &none, "spindle stopped");
    refused(&cycle("BORE X 0 Y 0 Z -9000 R 5000 Q 0 P 500 F 100000"), &none, "dwell is not supported");
    refused(&cycle("DEEP X 0 Y 0 Z -9000 R 5000 Q 0 P 0 F 100000"), &none, "no peck depth");
    refused(&op(1, "", CUT), &json!({ "EndUnits": "inch" }), "EndUnits");
    let bare = "PARAM SpindleSpeed 3000\nTOOL 1 T\nSECTION\nRapid X 0 Y 0 Z 5000\nENDSECTION\n";
    refused(bare, &none, "no clearance height stated");
}

#[test]
fn a_program_number_is_written_only_when_stated_and_never_a_macro_number() {
    let run = |n: u32| {
        let cps = std::fs::read_to_string(recorded::repo().join("assets/posts/lnc-mill.cps")).expect("read");
        let id = camcraft_post::post::js::ProgramId { number: n, numbered: true, ..Default::default() };
        engine::run_program_with(&cps, &machine(), &op(1, "", CUT), &Value::Null, &id)
    };
    assert!(posted(&op(1, "", CUT), &Value::Null).starts_with("%\n(LNC TEST MILL)\nG21\n"));
    assert!(run(42).expect("runs").program.starts_with("%\nO0042 (LNC TEST MILL)\nG21\n"));
    assert!(run(9001).is_err(), "O9001 is a macro number on this control");
}

#[test]
fn an_inch_program_writes_g20_and_inches() {
    let text = posted(&op(1, "", CUT), &json!({ "Units": "inch" }));
    in_order(&text, &["(INCH PROGRAM - SET THE CONTROL TO INCH BEFORE THE OFFSETS)", "G20"]);
    assert!(!posted(&op(1, "", CUT), &Value::Null).contains("INCH"));
    assert!(text.contains("\nG20\n") && text.contains("G01 X0.7874 Y0. Z-0.0394 F23.62"), "{text}");
}

#[test]
fn a_tool_change_is_followed_by_x_and_y_with_no_z_word_between() {
    in_order(&posted(&op(1, "", CUT), &json!({})), &["T01 M06", "S3000 M03", "M08", "G00 X0. Y0.", "G00 G43 H01 Z50."]);
}

/// The engine sends the header notes through `onComment`: whole, not cut at 40 characters.
#[test]
fn a_program_note_is_written_whole_and_cannot_end_the_program() {
    let cps = std::fs::read_to_string(recorded::repo().join("assets/posts/lnc-mill.cps")).expect("read");
    let note = "THE MODEL WAS CHECKED AT A REDUCED ACCURACY OF 0.02 MM (SEE %SETUP%)".to_owned();
    let id = camcraft_post::post::js::ProgramId { notes: vec![note], ..Default::default() };
    let text = engine::run_program_with(&cps, &machine(), &op(1, "", CUT), &Value::Null, &id).expect("runs").program;
    in_order(&text, &["G21", "(THE MODEL WAS CHECKED AT A REDUCED ACCURACY OF 0.02 MM SEE SETUP)"]);
}

#[test]
fn a_rapid_from_an_unknown_height_is_refused_and_never_loses_its_z_move() {
    let cps = std::fs::read_to_string(recorded::repo().join("assets/posts/lnc-mill.cps")).expect("read");
    let body = CUT.to_owned() + "Rapid X 40000 Y 9000 Z 30000\n";
    let without = |start: &str| {
        let src = format!("{cps}\nvar lncRapid = onRapid;\nonRapid = function () {{ if (properties.Z === 30) properties.{start} = null; lncRapid(); }};\n");
        engine::run_with(&src, &machine(), &op(1, "", &body), &Value::Null).expect("runs")
    };
    let out = without("StartZ");
    assert!(out.warnings.iter().any(|w| w.contains("a rapid from an unknown height")), "{:?}\n{}", out.warnings, out.program);
    for start in ["StartX", "StartY"] {
        let known_height = without(start);
        assert!(known_height.warnings.is_empty(), "{:?}", known_height.warnings);
        in_order(&known_height.program, &["G00 Z30.", "G00 X40. Y9."]);
    }
}

/// The operator is asked to clamp the part again: Z goes up first, whatever the name of the next setup.
#[test]
fn a_setup_change_lifts_z_also_when_the_next_setup_has_no_writable_name() {
    for (name, said) in [("Back", "BACK"), ("()", "UNNAMED SETUP")] {
        for (ask, code) in [("stop", "M00"), ("optional-stop", "M01")] {
            let first = op(1, "", CUT).replace("ENDSECTION\n", &format!("PARAM SetupChange {name}\nPARAM AfterOperation {ask}\nENDSECTION\n"));
            let text = posted(&(first + &op(2, "", CUT)), &Value::Null).to_uppercase();
            in_order(&text, &["G90 G53 G00 Z0.", &format!("(SETUP CHANGE - NEXT: {said})"), code]);
        }
    }
}
