//! #10170: jobs whose posted program goes through a fixture of another setup on a move that no path has
//! (the runs for the pre-read of pull request #10402). Each row names the posted line that goes through
//! the fixture, and expects the one question of the setup. Before the repair each row posted.
//! Provenance: our own jobs, through our own MCP server.

use super::{Client, tmp_dir};
use camcraft_app::geometry::{Point3, cube};
use serde_json::{Value, json};

type Box3 = [[f64; 2]; 3];

fn z(offset: f64) -> Value {
    json!({ "reference": "fixed", "offset": offset })
}

fn model(c: &mut Client, dir: &std::path::Path, name: &str, b: Box3) {
    let mesh = cube(Point3::new(b[0][0], b[1][0], b[2][0]), Point3::new(b[0][1], b[1][1], b[2][1]));
    let mut stl = String::from("solid b\n");
    for t in mesh.facets.iter() {
        stl.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            stl.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        stl.push_str("  endloop\n endfacet\n");
    }
    stl.push_str("endsolid b\n");
    let path = dir.join(format!("{name}.stl"));
    std::fs::write(&path, stl).expect("the file");
    c.ok("import_model", json!({ "path": path.display().to_string(), "name": name }));
}

/// A block of 100 x 60 x 20 mm, its top at Z10, in Setup1; Setup2 takes the same block.
fn block(dir: &std::path::Path, machine: Option<&str>, dx: f64) -> Client {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    if let Some(name) = machine {
        c.ok("load_machine", json!({ "builtin": name }));
    }
    model(&mut c, dir, "part", [[dx - 50.0, dx + 50.0], [-30.0, 30.0], [-10.0, 0.0]]);
    c.ok("add_setup", json!({ "name": "Setup1" }));
    c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 60.0, "dz": 20.0 }, "origin": [dx, 0.0, -10.0] }));
    c.ok("add_setup", json!({ "name": "Setup2", "datum_from": "Setup1" }));
    c.ok("activate_setup", json!({ "name": "Setup1" }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c
}

fn slot(c: &mut Client, name: &str, tool: &str, (x, y): (f64, f64), width: f64, clear: f64) {
    c.ok("add_operation", json!({ "kind": "Slot", "name": name, "tool": tool, "source": "stock", "params": {
        "a": [x, -y], "b": [x, y], "width": width, "top_z": z(10.0), "bottom_z": z(6.0), "clearance_z": z(clear), "retract_z": z(12.0) } }));
}

fn drill(c: &mut Client, tool: &str, radius: f64) {
    c.ok("add_tool", json!({ "catalog": tool }));
    c.ok("add_operation", json!({ "kind": "Drill", "name": "B", "tool": tool, "source": "stock", "params": {
        "holes": [{ "xy": [35.0, 0.0], "radius": radius, "entry_z": 10.0, "floor_z": 4.0, "through": false, "stepped": false }],
        "clearance_z": z(20.0), "top_z": z(35.0), "bottom_z": z(4.0), "cycle": "drill" } }));
}

/// A cutter of 50 mm on a shank of 10 mm.
fn wide(c: &mut Client) {
    end_mill(c, "WIDE", 50.0, 10.0);
}

fn end_mill(c: &mut Client, name: &str, diameter: f64, shank: f64) {
    c.ok("add_tool", json!({ "name": name, "definition": {
        "kind": "end_mill", "diameter": diameter, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0, "width": 0.0, "flute_len": 10.0,
        "shank_d": shank, "shank_len": 80.0, "holder_d": 44.0, "holder_len": 35.0, "flutes": 4, "material_group": "aluminum", "tool_material": "carbide",
        "rpm": 3000.0, "feed": 800.0 } }));
}

/// Beside the shank and over the flutes of that cutter, when it stands at Z35 over X35 Y-25.
const ARM: Box3 = [[30.0, 40.0], [-49.0, -37.0], [55.0, 60.0]];

fn first_rapid(dir: &std::path::Path) -> (Client, Box3) {
    let mut c = block(dir, None, 0.0);
    slot(&mut c, "A", "EM-0400-2FL", (-35.0, 8.0), 6.0, 35.0);
    (c, [[-6.0, 6.0], [-20.0, 20.0], [0.0, 50.0]])
}

fn new_offset(dir: &std::path::Path) -> (Client, Box3) {
    let mut c = block(dir, None, 0.0);
    c.ok("add_setup", json!({ "name": "Setup3", "datum_from": "Setup1" }));
    c.ok("set_work_offset", json!({ "index": 2, "setup": "Setup2" }));
    c.ok("activate_setup", json!({ "name": "Setup1" }));
    slot(&mut c, "A", "EM-0400-2FL", (-35.0, 8.0), 6.0, 35.0);
    c.ok("activate_setup", json!({ "name": "Setup2" }));
    wide(&mut c);
    slot(&mut c, "B", "WIDE", (35.0, 25.0), 50.0, 35.0);
    (c, ARM)
}

fn tool_change(dir: &std::path::Path) -> (Client, Box3) {
    let mut c = block(dir, None, 0.0);
    slot(&mut c, "A", "EM-0400-2FL", (-35.0, 8.0), 6.0, 70.0);
    wide(&mut c);
    slot(&mut c, "B", "WIDE", (35.0, 25.0), 50.0, 35.0);
    (c, ARM)
}

fn r_over_clearance(dir: &std::path::Path) -> (Client, Box3) {
    let mut c = block(dir, None, 0.0);
    slot(&mut c, "A", "EM-0400-2FL", (-35.0, 8.0), 6.0, 40.0);
    drill(&mut c, "DR-0400", 2.0);
    (c, [[-6.0, 6.0], [-20.0, 20.0], [0.0, 30.0]])
}

fn g43_drop(dir: &std::path::Path) -> (Client, Box3) {
    let mut c = block(dir, None, 0.0);
    slot(&mut c, "A", "EM-0400-2FL", (-35.0, 8.0), 6.0, 40.0);
    drill(&mut c, "DR-1200", 6.0);
    (c, [[-46.0, -40.5], [-10.0, -6.0], [22.0, 30.0]])
}

fn mill_turn(dir: &std::path::Path) -> (Client, Box3) {
    let mut c = block(dir, Some("Mill-turn"), 300.0);
    slot(&mut c, "A", "EM-0400-2FL", (265.0, 8.0), 6.0, 35.0);
    slot(&mut c, "B", "EM-0400-2FL", (335.0, 8.0), 6.0, 35.0);
    // On the stock, and not in it: the way from slot to slot goes through it.
    (c, [[294.0, 306.0], [-20.0, 20.0], [12.0, 50.0]])
}

/// A 3+2 slot at the edge of the block, 60 degrees over, with the head that tilts.
fn tilted(dir: &std::path::Path, tool: &str) -> Client {
    let mut c = block(dir, Some("Tilt-head 5-axis"), 0.0);
    slot(&mut c, "A", "EM-0400-2FL", (-35.0, 8.0), 6.0, 50.0);
    if tool == "LONG" {
        end_mill(&mut c, tool, 4.0, 4.0);
    }
    c.ok("add_operation", json!({ "kind": "Slot", "name": "T", "tool": tool, "source": "stock", "params": {
        "a": [-8.0, 0.0], "b": [8.0, 0.0], "width": 6.0, "top_z": z(10.0), "bottom_z": z(8.0), "clearance_z": z(50.0), "retract_z": z(18.0),
        "tilt": { "basis_version": 1, "a_deg": 60.0, "b_deg": 0.0, "origin": [0.0, -30.0, 10.0] } } }));
    c
}

/// Over the first place of the tilted slot.
fn head_turns(dir: &std::path::Path) -> (Client, Box3) {
    (tilted(dir, "EM-0400-2FL"), [[-12.0, -4.0], [-64.5, -58.0], [46.0, 49.5]])
}

/// Beside the upright tool and beside the last pose: the tool goes through it while it turns.
fn while_the_head_turns(dir: &std::path::Path) -> (Client, Box3) {
    (tilted(dir, "LONG"), [[-12.0, -4.0], [-74.0, -70.0], [46.0, 49.5]])
}

/// The bar of 19.05 mm square on the microARC 4, with one flat at this A.
fn bar(dir: &std::path::Path, a: f64) -> Client {
    const R: f64 = 9.525;
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX + microARC 4" }));
    c.ok("add_setup", json!({ "name": "Setup1" }));
    c.ok("set_stock", json!({ "box": { "dx": 38.1, "dy": 2.0 * R, "dz": 2.0 * R }, "origin": [-19.05, 0.0, -R] }));
    model(&mut c, dir, "bar", [[-38.1, 0.0], [1.0 - R, R - 1.0], [1.0 - R, R - 1.0]]);
    c.ok("add_setup", json!({ "name": "Setup2" }));
    c.ok("activate_setup", json!({ "name": "Setup1" }));
    c.ok("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": [0.0, 0.0, 0.0] }));
    c.ok("add_tool", json!({ "name": "EM", "definition": {
        "kind": "end_mill", "diameter": 6.35, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0, "width": 0.0, "flute_len": 16.0,
        "shank_d": 6.35, "shank_len": 40.0, "holder_d": 30.0, "holder_len": 20.0, "flutes": 4, "material_group": "aluminum", "tool_material": "carbide",
        "rpm": 6000.0, "feed": 381.0 } }));
    c.ok("add_operation", json!({ "kind": "Slot", "name": "T", "tool": "EM", "source": "stock", "params": {
        "a": [-19.05, 0.0], "b": [-6.35, 0.0], "width": 6.35, "clearance_z": z(R + 12.7), "retract_z": z(R + 2.54), "top_z": z(R), "bottom_z": z(R - 0.38),
        "stepdown": 0.38, "stepover": 2.54, "feed": 381.0, "plunge_feed": 100.0, "tilt": { "basis_version": 1, "a_deg": a, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] } } }));
    c
}

/// 1.5 mm under the bar; the corner of the bar goes 3.9 mm deep on the way to A90.
fn block_on_the_table(dir: &std::path::Path) -> (Client, Box3) {
    (bar(dir, 90.0), [[-30.0, -8.0], [-4.0, 4.0], [-40.0, -11.0]])
}

fn across_the_line(dir: &std::path::Path) -> (Client, Box3) {
    (bar(dir, 90.0), [[-36.0, -28.0], [-4.0, 4.0], [-40.0, 4.0]])
}

/// Two slots at X-35 and X-25 with one tool, and a stop of the program between them. An operator can take the
/// tool out there, so the post changes it again and comes back from the stored point of `G30`.
fn stop(dir: &std::path::Path, how: &str) -> (Client, Box3) {
    let mut c = block(dir, None, 0.0);
    slot(&mut c, "A", "EM-0400-2FL", (-35.0, 8.0), 6.0, 60.0);
    if how == "setup" {
        c.ok("add_setup", json!({ "name": "Setup3", "datum_from": "Setup1" }));
    } else {
        c.ok("add_program_entry", json!({ "action": how, "after": "A" }));
    }
    slot(&mut c, "B", "EM-0400-2FL", (-25.0, 8.0), 6.0, 35.0);
    (c, [[10.0, 22.0], [-20.0, 20.0], [0.0, 50.0]])
}

fn pause(dir: &std::path::Path) -> (Client, Box3) {
    stop(dir, "program-stop")
}

fn optional_stop(dir: &std::path::Path) -> (Client, Box3) {
    stop(dir, "optional-stop")
}

fn stop_between_setups(dir: &std::path::Path) -> (Client, Box3) {
    stop(dir, "setup")
}

/// The bar with its flat on top: no path tilts, and the post turns the table to A0 from where it stands.
fn upright(dir: &std::path::Path) -> (Client, Box3) {
    (bar(dir, 0.0), [[-30.0, -8.0], [-4.0, 4.0], [-40.0, -11.0]])
}

/// The job, the post, the setup of the fixture and its mark "stands still", and the line that goes through it.
type Row = (fn(&std::path::Path) -> (Client, Box3), &'static str, &'static str, bool, &'static str);

/// None: the post asks. Else what it does.
fn no_question((job, post, owner, still, line): Row) -> Option<String> {
    let dir = tmp_dir("way-gaps");
    let (mut c, jaw) = job(&dir);
    c.ok("generate", json!({}));
    model(&mut c, &dir, "Jaw", jaw);
    c.ok("add_fixture", json!({ "model": "Jaw", "setup": owner }));
    if still {
        c.ok("set_fixture_fixed", json!({ "name": "Jaw", "fixed": true }));
    }
    // A body that stood in the stock can be the part, so its tag leaves a review note (#10060). The
    // tool refuses an operation with no note. The review is no answer to the question of the setup.
    for op in ["A", "B", "T"] {
        c.call("mark_operation_reviewed", json!({ "name": op }));
    }
    let out = dir.join("out.nc");
    let (refused, body) = c.call("post", json!({ "output": out.display().to_string(), "post": post }));
    if refused {
        let why = body.as_str().unwrap_or_default();
        assert!(why.contains("Are they all off the machine") && why.contains(&format!("'Jaw' ({owner})")), "{post}: another refusal: {why}");
        return None;
    }
    let text = std::fs::read_to_string(&out).expect("the program");
    assert!(text.lines().any(|l| l.trim() == line), "{post}: no line '{line}':\n{text}");
    let named = body["not_judged"].as_str().is_some_and(|l| l.contains("'Jaw'"));
    Some(format!("{post}: posts `{line}` through the jaw with no question; the report names the jaw: {named}"))
}

fn each_asks(rows: &[Row]) {
    let bad: Vec<String> = rows.iter().filter_map(|r| no_question(*r)).collect();
    assert!(bad.is_empty(), "{} of {} rows:\n{}", bad.len(), rows.len(), bad.join("\n"));
}

#[test]
fn the_first_rapid_at_the_clearance_height() {
    each_asks(&[(first_rapid, "Fanuc", "Setup2", false, "G00 X-34. Y-8. Z35."), (first_rapid, "LinuxCNC", "Setup2", false, "G0 X-34 Y-8")]);
}

#[test]
fn the_way_down_in_a_new_work_offset() {
    each_asks(&[(new_offset, "Fanuc", "Setup3", false, "G00 G43 H02 Z35."), (new_offset, "LinuxCNC", "Setup3", false, "G0 Z35")]);
}

#[test]
fn the_way_down_after_a_tool_change_on_centroid() {
    each_asks(&[(tool_change, "Centroid CNC12 Mill", "Setup2", false, "G00 Z35.")]);
}

#[test]
fn a_drill_with_its_r_plane_over_the_clearance_height() {
    each_asks(&[
        (r_over_clearance, "LinuxCNC", "Setup2", false, "G0 X35 Y0"),
        (r_over_clearance, "Tormach PathPilot", "Setup2", false, "G0 X35 Y0"),
        (g43_drop, "Fanuc", "Setup2", false, "G00 G43 H02 Z20."),
        (g43_drop, "Doosan DNM", "Setup2", false, "G00 G43 H02 Z20."),
    ]);
}

#[test]
fn two_slots_on_a_mill_turn() {
    each_asks(&[(mill_turn, "Fanuc", "Setup2", false, "G00 X336. Y-8. Z35.")]);
}

#[test]
fn a_block_on_the_table_with_no_mark_under_a_bar_that_turns() {
    each_asks(&[(block_on_the_table, "Tormach PathPilot", "Setup2", false, "G0 A90")]);
}

#[test]
fn steel_that_stands_still_across_the_rotary_line() {
    each_asks(&[(across_the_line, "Tormach PathPilot", "Setup2", true, "G0 A90")]);
}

#[test]
fn the_turn_of_a_tilting_head_to_a_3_plus_2_cut() {
    const TURN: &str = "G00 X-8. Y-65.141 Z29.134 A60. B0.";
    each_asks(&[(head_turns, "Fanuc", "Setup2", false, TURN), (while_the_head_turns, "Fanuc", "Setup2", false, TURN)]);
}

#[test]
fn a_stop_between_two_cuts_with_one_tool() {
    each_asks(&[
        (pause, "Tormach PathPilot", "Setup2", false, "G0 X-24 Y-8"),
        (optional_stop, "Tormach PathPilot", "Setup2", false, "G0 X-24 Y-8"),
        (stop_between_setups, "Tormach PathPilot", "Setup2", false, "G0 X-24 Y-8"),
    ]);
}

#[test]
fn an_upright_cut_on_a_table_that_turns() {
    each_asks(&[(upright, "Tormach PathPilot", "Setup2", false, "G0 A0"), (upright, "Tormach PathPilot", "Setup2", true, "G0 A0")]);
}
