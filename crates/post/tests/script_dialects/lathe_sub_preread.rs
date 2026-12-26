//! #7357: the wrong-spindle cases that a second reader of the sub-spindle post named. Each row
//! holds one: the words of the spindle that the section names, or a refusal, and never the plain
//! word that can drive the other spindle.
//!
//! Expected values come from the inputs: the made-up words of `codes()` and `sub_words()`, the
//! first spindle's own words below, and the sub-spindle's stated 1500 rpm.
//!
//! Gate map (#4599): covers camcraft_post::post (engine, sub_spindle_z), assets/posts/fanuc-lathe.cps.
//! Lane shape: all tests here run in milliseconds.

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::{AxisLimits, LiveToolCodes, Machine, SpindleCodes, WorkSpindle, ZSense};
use camcraft_post::post::cnc::{self, Record};
use camcraft_post::post::cnc_transfer::{HandOff, ReleaseRec};
use camcraft_post::post::engine;
use serde_json::{json, Value};

use super::lathe_sub_spindle::{at, codes, mv, post, sub, sub_lathe_words};

/// The first spindle's own words: its start code has a select word. Made up.
fn main_words() -> SpindleCodes {
    SpindleCodes { forward: Some("M03 P11".into()), reverse: Some("M04 P11".into()), stop: Some("M05 P11".into()) }
}

fn param(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

/// A plain turning section. The speed stands before the spindle's name, as the app writes them.
fn section(spindle: Option<&str>, rpm: f64) -> String {
    let mut r = vec![param("OperationName", json!("F1")), param("SpindleSpeed", json!(rpm)), Record::Tool { number: 2, name: "INSERT".into() }];
    r.extend(spindle.map(|id| param("WorkSpindle", json!(id))));
    r.push(Record::Section { begin: true });
    r.push(mv(MoveKind::Feed, 0.0, -10.0, Some(40.0)));
    r.push(Record::Section { begin: false });
    cnc::serialize(&r)
}

#[test]
fn a_section_that_names_no_spindle_starts_the_first_one_in_its_own_words() {
    let m = sub_lathe_words(Some(main_words()), sub(ZSense::Post, Some(codes())));
    let out = post(&m, &section(None, 800.0), &Value::Null);
    let p = &out.program;
    assert!(p.contains("G97 S800 M03 P11"), "{p}");
    let plain = |l: &str| ["M03", "M04", "M05"].iter().any(|w| l.contains(w)) && !l.contains("P11");
    assert!(!p.lines().any(plain), "a plain spindle word drives the selected spindle:\n{p}");
}

#[test]
fn a_script_without_sub_spindle_words_refuses_a_first_spindle_that_states_its_own() {
    // Such a script writes the plain codes for each section.
    let m = sub_lathe_words(Some(main_words()), sub(ZSense::Post, Some(codes())));
    let haas = include_str!("../../../../assets/posts/haas-lathe.cps");
    match engine::run_with(haas, &m, &section(None, 800.0), &Value::Null) {
        Ok(out) => panic!("posted with the plain codes:\n{}", out.program),
        Err(e) => assert!(e.to_string().contains("'main'"), "{e}"),
    }
}

#[test]
fn live_tooling_on_a_sub_spindle_whose_control_mirrors_z_is_refused_by_name() {
    // The machine states one set of C-axis words, and they are the first spindle's.
    let m = camcraft_post::post::machine::mirror(&Machine {
        model: "TestBench mill-turn with a sub-spindle".into(),
        kind: Some("mill-turn".into()),
        spindle_max: Some(6000.0),
        axes: vec![AxisLimits { name: "C".into(), rotary: true, axis: Some([0.0, 0.0, 1.0]), ..Default::default() }],
        live_tool: Some(LiveToolCodes {
            c_axis_on: "M1001".into(),
            c_axis_off: "M1002".into(),
            spindle_on: "M1003".into(),
            spindle_off: "M1004".into(),
        }),
        work_spindles: vec![WorkSpindle { id: "main".into(), ..WorkSpindle::default() }, sub(ZSense::Control, Some(codes()))],
        ..Default::default()
    });
    let mut hole = mv(MoveKind::Feed, 4.0, -10.0, Some(40.0));
    let mut above = mv(MoveKind::Rapid, 4.0, 1.0, None);
    for r in [&mut above, &mut hole] {
        if let Record::Move(m) = r {
            m.abc = Some([0.0, 0.0, 0.0]);
        }
    }
    let text = cnc::serialize(&[
        param("OperationName", json!("D1")),
        param("SpindleSpeed", json!(3000.0)),
        Record::Tool { number: 3, name: "DRILL".into() },
        param("WorkSpindle", json!("sub")),
        param("LiveTool", json!("radial")),
        Record::Section { begin: true },
        above,
        hole,
        Record::Section { begin: false },
    ]);
    let (said, program) = match engine::run_with(include_str!("../../../../assets/posts/fanuc-lathe.cps"), &m, &text, &Value::Null) {
        Ok(out) => (out.warnings.join("; "), out.program),
        Err(e) => (e.to_string(), String::new()),
    };
    assert!(said.contains("'sub'") && said.contains("live"), "said {said:?}\n{program}");
    assert!(!program.contains("M1001"), "the first spindle's C axis is switched on:\n{program}");
}

#[test]
fn an_unload_stops_the_receiving_spindle_before_its_chuck_opens() {
    let text = cnc::serialize(&[
        param("OperationName", json!("T1")),
        param("SpindleSpeed", json!(800.0)),
        Record::Tool { number: 1, name: "BLADE".into() },
        param("WorkSpindle", json!("main")),
        Record::Section { begin: true },
        Record::Transfer { from: 1, to: 2, hand: Some(HandOff { sync_rpm: 800.0, phase_deg: None, pickoff_z: 127.0, grip: 25.4, seat_check: false }) },
        mv(MoveKind::Feed, 0.0, -10.0, Some(40.0)),
        Record::Release(ReleaseRec { from: 1, to: 2, withdraw_z: 254.0, sever_check: false, unload: true, open_from: false }),
        Record::Section { begin: false },
    ]);
    let out = post(&sub_lathe_words(None, sub(ZSense::Post, Some(codes()))), &text, &Value::Null);
    let p = &out.program;
    assert!(out.warnings.is_empty(), "{:?}\n{p}", out.warnings);
    let open = p.rfind("M712").expect("the unload opens the chuck");
    assert!(at(p, "M702") < at(p, "M205") && at(p, "M205") < open, "sync off, stop, open:\n{p}");
}

#[test]
fn a_speed_that_stands_before_the_spindle_name_is_judged_by_that_spindle() {
    let m = sub_lathe_words(None, WorkSpindle { max_speed: Some(1500.0), ..sub(ZSense::Post, Some(codes())) });
    let out = post(&m, &section(Some("sub"), 2500.0), &Value::Null);
    assert!(out.warnings.iter().any(|w| w.contains("work spindle 'sub' maximum")), "{:?}\n{}", out.warnings, out.program);
}

#[test]
fn the_program_says_before_the_pick_off_that_its_z_is_not_verified_against_the_grip() {
    let text = cnc::serialize(&[
        param("SpindleSpeed", json!(800.0)),
        Record::Tool { number: 1, name: "BLADE".into() },
        param("WorkSpindle", json!("main")),
        Record::Section { begin: true },
        Record::Transfer { from: 1, to: 2, hand: Some(HandOff { sync_rpm: 800.0, phase_deg: None, pickoff_z: 127.0, grip: 25.4, seat_check: false }) },
        mv(MoveKind::Feed, 0.0, -10.0, Some(40.0)),
        Record::Release(ReleaseRec { from: 1, to: 2, withdraw_z: 254.0, sever_check: false, unload: false, open_from: false }),
        Record::Section { begin: false },
    ]);
    let m = sub_lathe_words(None, sub(ZSense::Post, Some(codes())));
    // 127 mm = 5 in, 25.4 mm = 1 in.
    for (units, said, moved) in [("mm", "B127. AT THE MACHINE - NOT VERIFIED AGAINST GRIP 25.4)", "G53 B127."), ("inch", "B5. AT THE MACHINE - NOT VERIFIED AGAINST GRIP 1 IN)", "G53 B5.")] {
        let out = post(&m, &text, &json!({ "Units": units }));
        let p = &out.program;
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let note = at(p, &format!("(CHECK PICK-OFF {said}"));
        assert!(note < at(p, moved), "{p}");
    }
}
