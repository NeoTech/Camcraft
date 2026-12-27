//! Provenance: synthetic XYZ records for #9378, Advantech-LNC 4408230009
//! and SYIL X and T Series ed. 2.1, table 33. No measured machine data.
//! Gate map: covers assets/posts/lnc-m6800.cps and camcraft_post::post::engine.

use camcraft_post::post::engine;
use serde_json::{Value, json};

const SCRIPT: &str = include_str!("../../../../assets/posts/lnc-m6800.cps");
const PATH: &str = "; HSMW-CNC v1
PARAM OperationName Outside
PARAM WorkOffset 2
PARAM OriginX 5.000000
PARAM OriginY -2.000000
PARAM OriginZ 1.000000
PARAM StockZTop 6.000000
PARAM ClearancePlane 15.000000
PARAM SpindleSpeed 2400.000000
TOOL 3 Test
SECTION
Rapid X 5000 Y -2000 Z 10000
Plunge X 5000 Y -2000 Z 8000 F 120000
Feed X 7000 Y -2000 Z 8000 F 250000
Arc CCW X 5000 Y 0 Z 8000 F 250000 I 5000 J -2000
Arc CW X 5000 Y 0 Z 8000 F 250000 I 5000 J -2000
Rapid X 5000 Y 0 Z 15000
ENDSECTION
";
const NEXT: &str = "PARAM OperationName Second
PARAM WorkOffset 6
PARAM StockZTop 1.000000
PARAM ClearancePlane 15.000000
PARAM SpindleSpeed 1200.000000
PARAM Coolant off
PARAM MillSpindle reverse
TOOL 7 Test
SECTION
Rapid X 2000 Y 3000 Z 4000
Feed X 2000 Y 3000 Z 3000 F 50000
ENDSECTION
";

pub(super) fn machine() -> Value {
    let mut m: Value =
        serde_json::from_str(include_str!("../../../../assets/machines/3axis-vmc.mch")).unwrap();
    m["name"] = json!("SYIL X7");
    m["kind"] = json!("mill");
    m["controller"] = json!({"identity":{"model":"LNC M6800","nc_software":"synthetic"}});
    m["tooling"] = json!({"tool_change":"changer","max_tool_number":16});
    m["safeRetractZ"] = json!(-2.5);
    m
}

pub(super) fn options() -> Value {
    json!({"verifiedM6800Software":"synthetic", "verifiedControlUnits":"mm"})
}

fn post(input: &str) -> String {
    let out = engine::run_with(SCRIPT, &machine(), input, &options()).unwrap();
    assert!(out.warnings.is_empty());
    out.program.replace("\r\n", "\n")
}

fn refused(m: &Value, path: &str, opts: &Value, why: &str) {
    let Err(error) = engine::run_with(SCRIPT, m, path, opts) else {
        panic!("expected refusal for {why}");
    };
    assert!(
        error
            .to_string()
            .to_lowercase()
            .contains(&why.to_lowercase()),
        "{why}: {error}"
    );
}

#[test]
fn metric_frame_world_origin_and_full_circle_in_two_halves() {
    let expected = "G17 G40 G80 G90 G94
M05
M09
G90 G53 Z-2.500
T3 M06
G55
S2400 M03
M08
G00 G43 H3 Z14.000
G00 X0.000 Y0.000
G00 Z9.000
G01 X0.000 Y0.000 Z7.000 F120.000
G01 X2.000 Y0.000 Z7.000 F250.000
G03 X0.000 Y2.000 I-2.000 J0.000 F250.000
G02 X0.000 Y-2.000 I0.000 J-2.000 F250.000
G02 X0.000 Y2.000 I0.000 J2.000 F250.000
G00 Z14.000
M05
M09
G90 G53 Z-2.500
M30
";
    assert_eq!(post(PATH), expected);
}

#[test]
fn each_machine_retract_requires_a_fresh_length_offset_even_for_the_same_tool() {
    let two_tools = post(&format!("{PATH}{NEXT}"));
    assert!(two_tools.contains(
        "G90 G53 Z-2.500\nT7 M06\nG59\nS1200 M04\nG00 G43 H7 Z15.000\nG00 X2.000 Y3.000\nG00 Z4.000"
    ));
    assert_eq!(two_tools.matches("M08").count(), 1);
    let one_tool = post(&format!("{PATH}{}", NEXT.replace("TOOL 7 Test\n", "")));
    assert!(one_tool.contains("G90 G53 Z-2.500\nG59\nS1200 M04\nG00 G43 H3 Z15.000"));
    assert_eq!(one_tool.matches("M06").count(), 1);
}

#[test]
fn app_machine_file_and_mirror_produce_the_same_program() {
    let mut file: Value =
        serde_json::from_str(include_str!("../../../../assets/machines/vmc.mch")).unwrap();
    file["general"]["model"] = json!("SYIL X7");
    file["controller"]["identity"] = machine()["controller"]["identity"].clone();
    file["tooling"] = machine()["tooling"].clone();
    file["kinematics"]["default"]["parts"][0]["parts"][1]["safe_retract"] = json!(-2.5);
    let out = engine::run_with(SCRIPT, &file, PATH, &options()).unwrap();
    assert_eq!(out.program.replace("\r\n", "\n"), post(PATH));
    refused(
        &file,
        &PATH.replace("2400.000000", "49.000000"),
        &options(),
        "rpm",
    );
    // Installation facts make checked_input parse and mirror even raw inch files.
    file["kinematics"]["default"]["units"]["length"] = json!("inch");
    file["kinematics"]["default"]["parts"][0]["parts"][1]["safe_retract"] = json!(-0.1);
    file["controller"]["arc_tolerance"] = json!(0.0001);
    let parsed = camcraft_post::machine::parse_mch(&file.to_string()).unwrap();
    let mirror = camcraft_post::post::machine::mirror(&parsed);
    let mut opts = options();
    opts["Units"] = json!("inch");
    opts["verifiedControlUnits"] = json!("inch");
    let path = PATH.replace("X 5000 Y 0", "X 6414 Y -586");
    let raw = engine::run_with(SCRIPT, &file, &path, &opts).unwrap();
    let mirrored = engine::run_with(SCRIPT, &mirror, &path, &opts).unwrap();
    assert_eq!(raw.program, mirrored.program);
    assert!(raw.program.contains("G03 X0.0557 Y0.0557 I-0.0787 J0.0000"));
    file["controller"]["arc_tolerance"] = json!(0.000001);
    refused(&file, &path, &opts, "50048");
}

#[test]
fn installation_and_units_must_match() {
    refused(&machine(), PATH, &Value::Null, "verify this installation");
    let mut opts = options();
    opts["Units"] = json!("inch");
    refused(&machine(), PATH, &opts, "inch");
    for (field, value, why) in [
        (
            "/controller/identity/model",
            json!("LNC M600"),
            "controller.identity.model",
        ),
        (
            "/controller/identity/nc_software",
            json!("other"),
            "verify this installation",
        ),
        ("/safeRetractZ", Value::Null, "safe_retract"),
        ("/safeRetractZ", json!(-0.0001), "safe_retract"),
        ("/tooling/tool_change", Value::Null, "changer"),
        (
            "/kinematics/static/head/toolStation/coolants/0/mCode",
            json!("M07"),
            "verified Flood",
        ),
        (
            "/kinematics/static/axes/1/speeds/normal",
            Value::Null,
            "axis feed limits",
        ),
        (
            "/kinematics/static/head/spindle/max",
            json!(0),
            "spindle maximum",
        ),
    ] {
        let mut m = machine();
        *m.pointer_mut(field).unwrap() = value;
        refused(&m, PATH, &options(), why);
    }
    let unconfirmed = json!({"verifiedM6800Software":"synthetic"});
    refused(&machine(), PATH, &unconfirmed, "verify control units");
    opts["Units"] = json!("mm");
    opts["verifiedControlUnits"] = json!("inch");
    refused(&machine(), PATH, &opts, "verify control units");
    let mut m = machine();
    m["kinematics"]["static"]["axes"]
        .as_array_mut()
        .unwrap()
        .pop();
    refused(&m, PATH, &options(), "XYZ");
    let mut m = machine();
    m["tooling"]["max_tool_number"] = json!(500);
    refused(
        &m,
        &PATH.replace("TOOL 3", "TOOL 401"),
        &options(),
        "H1..400",
    );
    m["feedRateMax"] = json!(100.0);
    refused(&m, PATH, &options(), "feed");
}

#[test]
fn native_inches_parked_a_and_reference_retract_are_explicit() {
    let path = "; HSMW-CNC v1
PARAM OperationName UnitTest
PARAM WorkOffset 1
PARAM StockZTop 6.350000
PARAM ClearancePlane 25.400000
PARAM SpindleSpeed 2100.000000
TOOL 12 Endmill
SECTION
Rapid X 12700 Y 0 Z 25400 A 0 B 0 C 0
Feed X 12700 Y 0 Z 12700 F 254000
Arc CCW X 0 Y 12700 Z 12700 F 508000 I 0 J 0
Rapid X 0 Y 12700 Z 25400
ENDSECTION
";
    let mut m = machine();
    m["units"] = json!("inch");
    m["rtcp"] = json!(false);
    m["safeRetractZ"] = json!(-2.54);
    m["tooling"]["max_tool_number"] = json!(12);
    m["kinematics"]["static"]["rotaries"] = json!([{
        "letter":"A", "direction":[1,0,0], "travel":[-180,180], "turnsPart":true
    }]);
    let mut opts = options();
    opts["Units"] = json!("inch");
    opts["verifiedControlUnits"] = json!("inch");
    refused(&m, path, &opts, "locked at zero");
    opts["verifiedParkedA"] = json!(true);
    let out = engine::run_with(SCRIPT, &m, path, &opts).unwrap().program;
    assert!(out.contains("G90 G53 Z-0.1000"));
    assert!(out.contains("T12 M06"));
    assert!(out.contains("G00 G43 H12 Z1.0000"));
    assert!(out.contains("G01 X0.5000 Y0.0000 Z0.5000 F10.0000"));
    assert!(out.contains("G03 X0.0000 Y0.5000 I-0.5000 J0.0000 F20.0000"));
    assert!(!out.contains(['A', 'B', 'C']));
    for word in ["G20", "G21", "M07", "M10", "M11"] {
        assert!(!out.split_whitespace().any(|s| s == word));
    }
    refused(&m, &path.replace("TOOL 12", "TOOL 13"), &opts, "tool");
    refused(&m, &path.replace("A 0", "A 90"), &opts, "rotary motion");
    refused(&m, &path.replace("B 0", "B 1"), &opts, "rotary motion");
    m["safeRetractZ"] = Value::Null;
    refused(&m, path, &opts, "safe_retract");
    opts["verifiedReferenceZ"] = json!(true);
    let home = engine::run_with(SCRIPT, &m, path, &opts)
        .unwrap()
        .program
        .replace("\r\n", "\n");
    assert_eq!(home.matches("G91 G28 Z0.0000\nG90\n").count(), 2);
    assert!(!home.contains("G53"));
    m["kinematics"]["static"]["rotaries"][0]["travel"] = Value::Null;
    refused(&m, path, &opts, "locked at zero");
    m["kinematics"]["static"]["rotaries"][0]["travel"] = json!([-180,180]);
    m["kinematics"]["static"]["rotaries"][0]["direction"] = json!([0, 1, 0]);
    refused(&m, path, &opts, "locked at zero");
}

#[test]
fn rounded_arcs_use_the_configured_radius_limit_and_written_incremental_centre() {
    let recorded = include_str!("../recorded/streams/arcs.cnc");
    refused(&machine(), recorded, &options(), "planar XY");
    let (entry, _) = recorded.split_once("Arc CCW").unwrap();
    let path = format!(
        "{entry}Arc CCW X 7071 Y 7071 Z 0 F 800000 I 0 J 0\nRapid X 7071 Y 7071 Z 15000\nENDSECTION\n"
    );
    refused(&machine(), &path, &options(), "50048");
    let mut m = machine();
    m["controller"]["arc_tolerance"] = json!(0.001);
    let out = engine::run_with(SCRIPT, &m, &path, &options()).unwrap();
    assert!(out.program.contains("G03 X7.071 Y7.071 I-10.000 J0.000"));
    refused(&m, &path.replace("7071", "7072"), &options(), "50048");
    m["controller"]["arc_tolerance"] = json!(0.00005);
    refused(&m, &path, &options(), "50048");
}

#[test]
fn short_arcs_never_become_a_full_circle_and_long_arcs_split() {
    let (entry, _) = PATH.split_once("Rapid X").unwrap();
    let entry = entry
        .replace("OriginX 5.", "OriginX 0.")
        .replace("OriginY -2.", "OriginY 0.");
    let short = format!(
        "{entry}Rapid X 10000 Y 0 Z 10000\nArc CCW X 10000 Y 0.2 Z 10000 F 100000 I 0 J 0\nENDSECTION\n"
    );
    assert!(!post(&short).contains("G03"));
    let long = post(&short.replace("CCW", "CW"));
    assert_eq!(long.matches("G02").count(), 2);
    // Same ray after rounding. The stream still describes a short sweep.
    let ray = format!(
        "{entry}Rapid X 10010.51 Y 5000 Z 10000\nArc CCW X 10010.498393 Y 5000.493788 Z 10000 F 100000 I 10000 J 5000\nENDSECTION\n"
    );
    assert!(post(&ray).contains("G01 X10.010 Y5.000"));
}

#[test]
fn preserve_setup_warnings_and_require_a_clear_exit_before_spindle_stop() {
    let id = camcraft_post::post::js::ProgramId {
        notes: vec!["Reduced accuracy".into()],
        ..Default::default()
    };
    let Err(error) = engine::run_program_with(SCRIPT, &machine(), PATH, &options(), &id) else {
        panic!("silent header note loss");
    };
    assert!(error.to_string().contains("program notes"));
    assert!(post(&PATH.replace("2400.000000", "2399.750000")).contains("S2400 M03"));
    refused(
        &machine(),
        &PATH.replace("2400.000000", "12000.100000"),
        &options(),
        "rpm",
    );
    refused(
        &machine(),
        &PATH.replace("Y 0 Z 15000", "Y 0 Z 6000"),
        &options(),
        "exit above stock",
    );
    let hop = PATH
        .replace("TOOL 3", "PARAM RetractPlane 10.000000\nTOOL 3")
        .replace("Y 0 Z 15000", "Y 0 Z 10000\nRapid X 21000 Y 0 Z 10000");
    refused(&machine(), &hop, &options(), "below clearance");
}

#[test]
fn unsupported_commands_and_unsafe_moves_fail_the_whole_program() {
    for (old, new, why) in [
        ("2400.000000", "0.000000", "rpm"),
        ("2400.000000", "13000.000000", "rpm"),
        ("StockZTop 6", "StockZTop 15", "ClearancePlane"),
        ("F 250000", "F 3100000", "feed"),
        ("TOOL 3", "PARAM Coolant mist\nTOOL 3", "coolant mist"),
        (
            "TOOL 3",
            "PARAM Coolant through-tool\nTOOL 3",
            "coolant through-tool",
        ),
        ("TOOL 3", "TOOL 0", "T and H"),
        ("Y 0 Z 15000", "Y 1 Z 15000", "mixed XY/Z"),
        ("Y 0 Z 15000", "Y 100 Z 8000", "below clearance"),
        ("CCW X 5000 Y 0", "CCW X 5000 Y 10", "unequal"),
        ("CCW X 5000 Y 0 Z 8000", "CCW X 5000 Y 0 Z 9500", "planar"),
        ("Z 10000", "Z 6000", "above stock"),
        (
            "Rapid X 5000 Y -2000 Z 10000",
            "Feed X 5000 Y -2000 Z 10000 F 20000",
            "first move",
        ),
        ("Z 10000", "Z 10000 A 5.000000", "rotary"),
        ("TOOL 3", "PARAM Smoothing 0.1\nTOOL 3", "Smoothing"),
        ("ENDSECTION", "COMP LEFT 2000\nENDSECTION", "G41"),
        ("TOOL 3", "PARAM ToolManualLoad 1\nTOOL 3", "ToolManualLoad"),
        ("TOOL 3", "PARAM SurfaceSpeed 100\nTOOL 3", "SurfaceSpeed"),
        ("TOOL 3", "TOOL 17", "tool"),
        (
            "TOOL 3",
            "PARAM ToolKind touch probe\nTOOL 3",
            "probe tools",
        ),
        ("WorkOffset 2", "WorkOffset 7", "offset"),
        ("ENDSECTION", "PROBE 20\nENDSECTION", "probing"),
        ("ENDSECTION", "GUARD 0 0 0 F 5000\nENDSECTION", "prob"),
        ("ENDSECTION", "PART LOAD\nENDSECTION", "part loading"),
        (
            "ENDSECTION",
            "CYCLE TAP X 5000 Y 0 Z 1000 R 10000 ENTRY 5000 Q 0 P 0 F 100000 AT 0\nENDSECTION",
            "tapping",
        ),
        (
            "ENDSECTION",
            "CYCLE DRILL X 5000 Y 0 Z 1000 R 10000 ENTRY 5000 Q 0 P 0 F 100000 AT 0\nENDSECTION",
            "canned cycles",
        ),
        ("ENDSECTION", "WARN unsafe_test\nENDSECTION", "unsafe_test"),
        (
            "ENDSECTION",
            "PARAM OriginZ 3.000000\nENDSECTION",
            "parameter change",
        ),
    ] {
        assert!(PATH.contains(old));
        refused(&machine(), &PATH.replacen(old, new, 1), &options(), why);
    }
}
