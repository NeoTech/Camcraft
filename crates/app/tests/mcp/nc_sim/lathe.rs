//! Headless MCP `simulate_gcode` tests for 2-axis lathe dialects (#2226).
//! Provenance: synthetic face cuts with CamCraft's catalog insert and LinuxCNC Lathe User Information §§3, 7.1, 7.3.

use super::{Client, TOOL};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const INSERT: &str = "TN-1600-0R8";

// At orientation 2 the programmed Z25 puts the nose centre at Z25.8.
// X-2 in diameter mode takes the centre 0.2 mm past the spindle axis.
const FANUC_FACE_NC: &str = "\
G21 G18 G40 G80 G99 G54
T0101
G50 S3000
G97 S1200 M03
G00 X26. Z31.
G01 Z25. F0.1
G01 X-2. F0.1
G00 Z31.
M05
M30
";

const TORMACH_FACE_NC: &str = "\
G7 G18 G21 G40 G90 G95 G54
T0101
G97 S1200 M3
G0 X26. Z31.
G1 Z25. F0.1
G1 X-2. F0.1
G0 Z31.
M5
M30
";

fn lathe_client() -> Client {
    let mut client = Client::new();
    client.ok("add_setup", json!({}));
    client.ok("set_stock", json!({ "cylinder": { "diameter": 24.0, "height": 25.8 } }));
    client.ok("load_machine", json!({ "builtin": "Lathe" }));
    client.ok("add_tool", json!({ "catalog": INSERT }));
    client
}

fn input(path: &Path, dialect: &str, tool: &str) -> Value {
    json!({
        "path": path,
        "dialect": dialect,
        "setup": "Setup1",
        "tool_map": { "1": tool },
        "initial_position_mm": [30, 0, 35]
    })
}

#[test]
fn accepts_fanuc_lathe_and_tormach_lathe_dialects_and_returns_turning_reports() {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let mut client = lathe_client();

    let listed = client.request("tools/list", json!({}));
    let sim_tool = listed["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .find(|row| row["name"] == TOOL)
        .expect("simulate_gcode tool");
    let dialects: Vec<&str> = sim_tool["inputSchema"]["properties"]["dialect"]["enum"]
        .as_array()
        .expect("dialect enum")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(dialects.contains(&"fanuc-lathe"), "{dialects:?}");
    assert!(dialects.contains(&"tormach-lathe"), "{dialects:?}");

    for (dialect_name, nc, first_line) in [("fanuc-lathe", FANUC_FACE_NC, 5), ("tormach-lathe", TORMACH_FACE_NC, 4)] {
        let path = dir.path().join(format!("{dialect_name}.nc"));
        fs::write(&path, nc).expect("write lathe nc");
        let report = client.ok(TOOL, input(&path, dialect_name, INSERT));
        assert_eq!(report["section_count"], json!(1), "{dialect_name}: {report}");
        assert_eq!(report["move_count"], json!(4), "{report}");
        let section = &report["sections"][0];
        assert_eq!(section["first_line"], json!(first_line), "{report}");
        assert_eq!(section["tool_number"], json!(1), "{report}");
        assert_eq!(section["tool"], json!(INSERT), "{report}");
        assert_eq!(report["findings"], json!([]), "{dialect_name}: {report}");
        assert_eq!(report["program_problems"], json!([]), "{report}");
        let top = report["stock"]["max_top_z_mm"].as_f64().expect("max_top_z_mm");
        let cell = report["stock"]["cell_mm"].as_f64().expect("cell_mm");
        println!("MCP {dialect_name} face, T1 {INSERT}, first line {first_line}, cell {cell:.6} mm, top {top:.9} mm");
        assert!((top - 25.0).abs() <= 1e-4, "{dialect_name}: expected top 25.0, got {top}");
    }
}

#[test]
fn refuses_milling_tool_and_reports_stopped_spindle_on_lathe_dialect() {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let mut client = lathe_client();
    client.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));

    let path = dir.path().join("bad_tool.nc");
    fs::write(&path, FANUC_FACE_NC).expect("write nc");
    let why = client.refused(TOOL, input(&path, "fanuc-lathe", "EM-0400-2FL"));
    assert!(why.contains("line 5: unmapped tools T1") && why.contains("2-axis lathe"), "{why}");

    let stopped = dir.path().join("stopped.nc");
    fs::write(
        &stopped,
        "G21 G18 G99 G54\nT0101\nG97 S1200 M05\nG00 X26. Z25.\nG01 X18. F0.1\nG00 Z35.\nM30\n",
    )
    .expect("write stopped nc");
    let report = client.ok(TOOL, input(&stopped, "fanuc-lathe", INSERT));
    let findings = report["findings"].as_array().expect("findings");
    println!("MCP fanuc-lathe refused {why}, stopped cut {findings:?}");
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["kind"], "spindle_stopped", "{report}");
    assert_eq!(findings[0]["line"], 5, "{report}");
}

#[test]
fn refuses_lathe_reference_returns_outside_the_work_xz_plane() {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let mut client = lathe_client();
    for (dialect, code, param, origin_y, home_y) in [
        ("fanuc-lathe", "G28", "g28_machine_mm", 5, 0),
        ("tormach-lathe", "G30", "g30_machine_mm", 0, 5),
    ] {
        let path = dir.path().join(format!("{dialect}.nc"));
        fs::write(&path, format!("G21 G18 G54\nT0101\n{code}\nM30\n")).expect("write reference return");
        let mut args = input(&path, dialect, INSERT);
        // Machine X is a radius in mm. The return is at work X35 Z40, but Y differs by 5 mm.
        args["work_origin_machine_mm"] = json!([5, origin_y, 10]);
        args[param] = json!([40, home_y, 50]);
        let why = client.refused(TOOL, args);
        assert!(why.contains("line 3:") && why.contains(code) && why.contains('Y'), "{dialect}: {why}");
        println!("MCP {dialect} refused {why}");
    }
}
