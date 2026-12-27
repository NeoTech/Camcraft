//! #4599 part a: work spindles in the machine file. A work spindle is a head that turns the
//! part, with a stable id and its own limits. A second work spindle states the linear axis it
//! stands on and who mirrors its Z. An old lathe file reads with one work spindle, `main`.
//!
//! Gate map (#4599): covers camcraft_post::machine (work_spindle, parse), camcraft_post::post::machine.

use camcraft_post::machine::{parse_mch, ZSense};
use camcraft_post::post::machine;
use serde_json::{json, Value};

/// A two-axis lathe with a main spindle and a sub-spindle on its own Z (letter `Z2`).
fn sub_spindle_lathe(main_ws: Value, sub_ws: Value) -> String {
    json!({
        "general": { "model": "SUB LATHE", "vendor": "Camcraft", "kind": "lathe" },
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "parts": [{ "id": "bed", "name": "bed", "type": "table", "parts": [
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -2.0, "max": 200.0 }, "parts": [
                    { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -400.0, "max": 10.0 } }
                ] },
                { "id": "ms", "name": "main", "type": "head", "work_spindle": main_ws,
                  "spindle": { "min_speed": 20.0, "max_speed": 5000.0, "power": 15.0 } },
                { "id": "z2", "name": "Z2", "type": "linear", "travel": { "min": 0.0, "max": 600.0 }, "parts": [
                    { "id": "ss", "name": "sub", "type": "head", "work_spindle": sub_ws,
                      "spindle": { "min_speed": 30.0, "max_speed": 6000.0, "power": 7.5 } }
                ] }
            ] }]
        } },
        "tooling": { "number_of_tools": 12 }
    })
    .to_string()
}

#[test]
fn a_main_and_a_sub_spindle_read_with_ids_and_their_own_limits() {
    let m = parse_mch(&sub_spindle_lathe(
        json!({ "id": "main" }),
        json!({ "id": "sub", "z_axis": "Z2", "z_sense": "post" }),
    ))
    .expect("valid file");
    let ids: Vec<&str> = m.work_spindles.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["main", "sub"]);
    assert_eq!(m.work_spindles[0].max_speed, Some(5000.0));
    assert_eq!(m.work_spindles[1].max_speed, Some(6000.0));
    assert_eq!(m.work_spindles[1].power, Some(7.5));
    assert_eq!(m.work_spindles[1].z_axis.as_deref(), Some("Z2"));
    assert_eq!(m.work_spindles[1].z_sense, Some(ZSense::Post));
    // `spindles` keeps its old meaning: every head that states a spindle.
    assert_eq!(m.spindles, Some(2));
}

#[test]
fn an_old_lathe_file_reads_one_work_spindle_named_main() {
    let m = parse_mch(include_str!("../../../../assets/machines/lathe.mch")).expect("shipped lathe");
    assert_eq!(m.work_spindles.len(), 1);
    assert_eq!(m.work_spindles[0].id, "main");
    assert_eq!(m.work_spindles[0].max_speed, Some(5000.0));
    assert_eq!(m.spindles, Some(1));
}

#[test]
fn a_mill_has_no_work_spindle() {
    let m = parse_mch(include_str!("../../../../assets/machines/tilthead.mch")).expect("shipped mill");
    assert!(m.work_spindles.is_empty(), "{:?}", m.work_spindles);
}

/// A mill-turn with a milling head and one stated work spindle: `spindles` counts two heads, but
/// only one turns the part.
#[test]
fn a_milling_head_is_not_a_work_spindle_when_the_file_states_one() {
    let mut v: Value = serde_json::from_str(&sub_spindle_lathe(json!({ "id": "main" }), json!(null))).expect("json");
    v["general"]["kind"] = json!("mill-turn");
    let sub = &mut v["kinematics"]["default"]["parts"][0]["parts"][2]["parts"][0];
    sub.as_object_mut().expect("part").remove("work_spindle");
    let m = parse_mch(&v.to_string()).expect("valid file");
    assert_eq!(m.spindles, Some(2));
    assert_eq!(m.work_spindles.len(), 1);
    assert_eq!(m.work_spindles[0].id, "main");
}

#[test]
fn each_bad_work_spindle_is_refused_by_name() {
    let cases = [
        (json!({ "id": "main" }), json!({ "id": "main", "z_axis": "Z2", "z_sense": "post" }), "twice"),
        (json!({ "id": "" }), json!({ "id": "sub", "z_axis": "Z2", "z_sense": "post" }), "id"),
        (json!({ "id": "main" }), json!({ "id": "sub", "z_sense": "post" }), "z_axis"),
        (json!({ "id": "main" }), json!({ "id": "sub", "z_axis": "Z2" }), "z_sense"),
        (json!({ "id": "main" }), json!({ "id": "sub", "z_axis": "Q", "z_sense": "post" }), "Q"),
        (json!({ "id": "main" }), json!({ "id": "sub", "z_axis": "Z2", "z_sense": "maybe" }), "z_sense"),
        (json!({ "id": "main" }), json!({ "id": "sub", "z_axis": "Z2", "z_sense": "post", "c_axis": "C9" }), "C9"),
        (json!("main"), json!({ "id": "sub", "z_axis": "Z2", "z_sense": "post" }), "work_spindle"),
    ];
    for (main, sub, word) in cases {
        let err = parse_mch(&sub_spindle_lathe(main.clone(), sub.clone())).expect_err("refused");
        assert!(err.contains("work_spindle") && err.contains(word), "{main} / {sub}: {err}");
    }
}

#[test]
fn a_work_spindle_on_a_part_that_is_not_a_head_is_refused() {
    let mut v: Value = serde_json::from_str(&sub_spindle_lathe(json!({ "id": "main" }), json!(null))).expect("json");
    v["kinematics"]["default"]["parts"][0]["parts"][2]["parts"][0]
        .as_object_mut()
        .expect("part")
        .remove("work_spindle");
    v["kinematics"]["default"]["parts"][0]["parts"][2]["work_spindle"] = json!({ "id": "sub" });
    let err = parse_mch(&v.to_string()).expect_err("refused");
    assert!(err.contains("work_spindle") && err.contains("head"), "{err}");
}

#[test]
fn the_script_sees_the_work_spindles() {
    let m = parse_mch(&sub_spindle_lathe(
        json!({ "id": "main" }),
        json!({ "id": "sub", "z_axis": "Z2", "z_sense": "control" }),
    ))
    .expect("valid file");
    let props = machine::script_props(&machine::mirror(&m));
    let ws = props["workSpindles"].as_array().expect("workSpindles");
    assert_eq!(ws.len(), 2);
    assert_eq!(ws[1]["id"], json!("sub"));
    assert_eq!(ws[1]["max"], json!(6000.0));
    assert_eq!(ws[1]["zAxis"], json!("Z2"));
    assert_eq!(ws[1]["zSense"], json!("control"));
    let mill = parse_mch(include_str!("../../../../assets/machines/tilthead.mch")).expect("mill");
    assert_eq!(machine::script_props(&machine::mirror(&mill))["workSpindles"], json!([]));
}

#[test]
fn a_sub_spindle_states_its_own_start_and_stop_words() {
    // Second review of #4600: the words that start and stop a work spindle that is not the first
    // are machine data, read by name and refused when they are not one control word.
    let sub = |words: Value| json!({ "id": "sub", "z_axis": "Z2", "z_sense": "post", "spindle_words": words });
    let m = parse_mch(&sub_spindle_lathe(json!({ "id": "main" }), sub(json!({ "forward": "M203", "reverse": "M204", "stop": "M205" }))))
        .expect("valid file");
    let w = m.work_spindles[1].spindle_words.as_ref().expect("stated");
    assert_eq!((w.forward.as_deref(), w.reverse.as_deref(), w.stop.as_deref()), (Some("M203"), Some("M204"), Some("M205")));
    assert!(m.work_spindles[0].spindle_words.is_none(), "main states none");
    let props = machine::script_props(&machine::mirror(&m));
    assert_eq!(props["workSpindles"][1]["spindleWords"], json!({ "forward": "M203", "reverse": "M204", "stop": "M205" }));
    assert_eq!(props["workSpindles"][0]["spindleWords"], json!(null));
    for (bad, word) in [
        (json!({ "start": "M203" }), "start"),
        (json!({ "forward": "M 203" }), "forward"),
        (json!({ "forward": 203 }), "forward"),
        (json!("M203"), "spindle_words"),
        (json!({ "forward": "M" }), "forward"),
        (json!({ "forward": "M203", "reverse": "M203" }), "forward and reverse"),
        (json!({ "forward": "M203", "stop": "m203" }), "forward and stop"),
        (json!({ "reverse": "M04", "stop": "M4" }), "reverse and stop"),
    ] {
        let err = parse_mch(&sub_spindle_lathe(json!({ "id": "main" }), sub(bad.clone()))).expect_err("refused");
        assert!(err.contains("'sub'") && err.contains("spindle_words") && err.contains(word), "{bad}: {err}");
    }
}
