//! #9902: MCP, project-file round-trip, verify, and post coverage for Face
//! `one_way`, `direction_angle`, and `stepover_overrun`.
//! Provenance: the generic operation tools and the Camcraft project schema.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::{Value, json};

fn face_row(client: &mut Client) -> Value {
    client.ok("get_job", json!({}))["operations"][0].clone()
}

fn assert_current(client: &mut Client, row: &Value) {
    let ver = client.ok("verify", json!({ "name": "Face" }));
    crate::common::status_word::assert_word(row, &ver);
}

#[test]
fn face_pass_options_mcp_verify_post_and_project_round_trip() {
    let dir = tmp_dir("face-pass-options");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut client = Client::new();
    client.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    client.ok("import_model", json!({ "path": stl }));
    client.ok("set_stock", json!({ "box": { "dx": 46.0, "dy": 46.0, "dz": 16.0 } }));
    client.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    client.ok(
        "add_operation",
        json!({ "kind": "Face", "tool": "EM-0600-4FL", "source": "stock", "name": "Face" }),
    );
    client.ok("generate", json!({ "name": "Face" }));
    let row = face_row(&mut client);
    assert_current(&mut client, &row);

    // Save legacy-equivalent project (all three opt-in fields omitted at defaults, version stays v88).
    let legacy = dir.join("legacy-face.camproj");
    client.ok("save_project", json!({ "path": legacy }));
    let raw: Value = serde_json::from_slice(&std::fs::read(&legacy).unwrap()).unwrap();
    assert_eq!(
        raw["version"].as_u64(),
        Some(u64::from(camcraft_app::project::PROJECT_VERSION)),
        "default Face must keep PROJECT_VERSION ({})",
        camcraft_app::project::PROJECT_VERSION
    );
    let saved_face = raw["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Face")
        .unwrap()["operation"]["params"]["face"]
        .as_object()
        .unwrap();
    for k in ["one_way", "direction_angle", "stepover_overrun"] {
        assert!(!saved_face.contains_key(k), "default {k} should be omitted from saved JSON: {saved_face:?}");
    }

    // list_operation_types advertises all three new Face fields.
    let kinds = client.ok("list_operation_types", json!({}));
    let face_fields = kinds["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "face")
        .unwrap()["fields"]
        .as_array()
        .unwrap();
    for (name, ty) in [("one_way", "boolean"), ("direction_angle", "number"), ("stepover_overrun", "number")] {
        assert!(
            face_fields.iter().any(|f| f["name"] == name && f["type"] == ty),
            "list_operation_types missing face.{name} ({ty}): {face_fields:?}"
        );
    }

    // Pin each individual option's stamp byte (marks Current -> Stale) and v117 version step.
    let face_opts_v = u64::from(camcraft_app::project::FACE_PASS_OPTIONS_PROJECT_VERSION);
    for (label, patch) in [
        ("one_way", json!({ "one_way": true })),
        ("direction_angle", json!({ "one_way": false, "direction_angle": 90.0 })),
        ("stepover_overrun", json!({ "direction_angle": 0.0, "stepover_overrun": 1.5 })),
    ] {
        client.ok("edit_operation", json!({ "name": "Face", "params": patch }));
        assert_eq!(face_row(&mut client)["status"], "stale", "{label} must invalidate cached Face stamp");
        let pfile = dir.join(format!("v{face_opts_v}-{label}.camproj"));
        client.ok("save_project", json!({ "path": pfile }));
        let saved: Value = serde_json::from_slice(&std::fs::read(&pfile).unwrap()).unwrap();
        assert_eq!(saved["version"].as_u64(), Some(face_opts_v), "{label} must step saved project version to v{face_opts_v}");
        client.ok("generate", json!({ "name": "Face" }));
        let cur = face_row(&mut client);
        assert_current(&mut client, &cur);
        if label == "direction_angle" {
            // Pin generate.rs direction_angle wiring: 90 deg must post Y-aligned G1 passes (Y-26..Y26), not X-aligned.
            let nc90 = dir.join("face-90.nc");
            client.ok("post", json!({ "output": nc90.display().to_string(), "post": "Fanuc" }));
            let g90 = std::fs::read_to_string(&nc90).unwrap();
            let coord = |line: &str, axis: char| -> Option<f64> {
                line.split_whitespace()
                    .find_map(|tok| tok.strip_prefix(axis).and_then(|v| v.parse::<f64>().ok()))
            };
            let mut prev: Option<(f64, f64)> = None;
            let (mut long_y, mut long_x) = (0usize, 0usize);
            for line in g90.lines() {
                if let (Some(x), Some(y)) = (coord(line, 'X'), coord(line, 'Y')) {
                    if (line.starts_with("G1 ") || line.starts_with("G01 "))
                        && let Some((px, py)) = prev
                    {
                        let (dx, dy) = ((x - px).abs(), (y - py).abs());
                        if dy > 40.0 && dx < 1e-3 { long_y += 1; }
                        if dx > 40.0 && dy < 1e-3 { long_x += 1; }
                    }
                    prev = Some((x, y));
                }
            }
            assert!(long_y >= 10 && long_x == 0, "90 deg Face must post Y-aligned passes: y={long_y}, x={long_x}\n{g90}");
        }
    }
    // Reset to defaults so the combined undo/redo check below starts from a Current legacy Face.
    client.ok("edit_operation", json!({ "name": "Face", "params": { "stepover_overrun": 0.0 } }));
    client.ok("generate", json!({ "name": "Face" }));
    let reset_row = face_row(&mut client);
    assert_current(&mut client, &reset_row);

    // Edit all three options; cache becomes stale; undo restores current status.
    let edit = client.ok(
        "edit_operation",
        json!({
            "name": "Face",
            "params": { "one_way": true, "direction_angle": 45.0, "stepover_overrun": 1.5 }
        }),
    );
    assert_eq!(edit["params"]["face"]["one_way"], true);
    assert_eq!(edit["params"]["face"]["direction_angle"], 45.0);
    assert_eq!(edit["params"]["face"]["stepover_overrun"], 1.5);
    assert_eq!(face_row(&mut client)["status"], "stale");

    client.ok("undo", json!({}));
    let undone = face_row(&mut client);
    assert_current(&mut client, &undone);

    client.ok("redo", json!({}));
    let redone = face_row(&mut client);
    assert_eq!(redone["params"]["face"]["one_way"], true);
    assert_eq!(redone["params"]["face"]["direction_angle"], 45.0);
    assert_eq!(redone["params"]["face"]["stepover_overrun"], 1.5);
    assert_eq!(redone["status"], "stale");

    // Validation refusals at edit_operation.
    for bad in [
        json!({ "direction_angle": -0.001 }),
        json!({ "direction_angle": 360.0 }),
        json!({ "stepover_overrun": -0.5 }),
        json!({ "blend_turns": true }), // conflicts with one_way: true
    ] {
        let err = client.refused("edit_operation", json!({ "name": "Face", "params": bad }));
        assert!(!err.is_empty(), "{bad}");
    }

    // Generate, verify clean (no gouges), and post valid G-code.
    client.ok("generate", json!({ "name": "Face" }));
    let report = client.ok("verify", json!({ "name": "Face" }));
    crate::common::status_word::assert_word(&report["operations"][0], &report);
    assert!(
        report["findings"].as_array().unwrap().iter().all(|f| f["kind"] != "gouge"),
        "{report}"
    );
    let nc = dir.join("face.nc");
    client.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let gcode = std::fs::read_to_string(&nc).unwrap();
    assert!(gcode.contains("G0") && gcode.contains("G1"), "posted G-code should contain rapids and feeds");

    // Save/open round-trip preserves all three fields and keeps status current.
    let updated = dir.join("updated-face.camproj");
    client.ok("save_project", json!({ "path": updated }));
    client.ok("open_project", json!({ "path": updated }));
    let restored = face_row(&mut client);
    assert_eq!(restored["params"]["face"]["one_way"], true);
    assert_eq!(restored["params"]["face"]["direction_angle"], 45.0);
    assert_eq!(restored["params"]["face"]["stepover_overrun"], 1.5);
    assert_current(&mut client, &restored);

    // Explicit reset back to defaults is accepted by params_patch.
    client.ok(
        "edit_operation",
        json!({
            "name": "Face",
            "params": { "one_way": false, "direction_angle": 0.0, "stepover_overrun": 0.0 }
        }),
    );

    // Legacy file opens with defaults and its old cache remains current.
    client.ok("open_project", json!({ "path": legacy }));
    let legacy_row = face_row(&mut client);
    assert_current(&mut client, &legacy_row);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_way_air_lead_refuses_exclude_beside_later_row_and_open_boundary_refuses_angle() {
    let dir = tmp_dir("face-pass-options-guards");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);

    // 1. BLOCKER 2 end-to-end: non-centre-cutting tool facing an inner patch on a wider stock
    //    with an exclude boundary beside a LATER one-way row only must refuse by name.
    let mut client = Client::new();
    client.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    client.ok("import_model", json!({ "path": stl }));
    client.ok("set_stock", json!({ "box": { "dx": 200.0, "dy": 120.0, "dz": 16.0 } }));
    client.ok("add_tool", json!({ "catalog": "Router surfacing 25 mm" }));
    // Block is 40x40 centered at (0,0) (X -20..20, Y -20..20); tool D=25 (r=12.5).
    // Conventional one-way (`climb: false`) runs +X starting at Y=-7.5 and stepping up to Y=+7.5.
    // Put a DXF exclude rectangle at X -85..-70, Y +15..+30: clear of row 0 (Y=-7.5, disc top +5.0),
    // clear of face_band_sane, but directly across row 1's air run-on (Y=+7.5, disc top +20.0).
    let dxf = dir.join("excl.dxf");
    let dxf_text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
        0\nLWPOLYLINE\n8\nexcl\n90\n4\n70\n1\n10\n-85\n20\n15\n10\n-70\n20\n15\n10\n-70\n20\n30\n10\n-85\n20\n30\n\
        0\nENDSEC\n0\nEOF\n";
    std::fs::write(&dxf, dxf_text).unwrap();
    client.ok("import_dxf", json!({ "path": dxf.display().to_string(), "name": "fence" }));
    let feats = client.ok("list_features", json!({ "model": "fence" }));
    let excl_id = feats["chains"][0]["id"].as_str().unwrap().to_owned();

    client.ok(
        "add_operation",
        json!({
            "kind": "Face",
            "tool": "Router surfacing 25 mm",
            "source": "block",
            "name": "Face",
            "params": { "stepover": 10.0, "climb": false, "one_way": true }
        }),
    );
    client.ok(
        "set_operation_area",
        json!({ "operation": "Face", "area": { "extra": [{ "mode": "exclude", "picks": [{ "model": "fence", "id": excl_id }] }] } }),
    );
    let err_msg = client.refused("generate", json!({ "name": "Face" }));
    assert!(
        err_msg.contains("one-way row") && err_msg.contains("exclude boundary"),
        "expected later one-way row exclude refusal, got: {err_msg}"
    );
    // Control: turning one_way off (climb serpentine starts at Y=-7.5 running +X) clears the +Y exclude box.
    client.ok("edit_operation", json!({ "name": "Face", "params": { "climb": true, "one_way": false } }));
    client.ok("generate", json!({ "name": "Face" }));

    // 2. SHOULD-FIX 1 & 3 end-to-end: tiny non-zero direction_angle (0.001 deg, which would NOT
    //    trip face_band_sane) refuses by name on BOTH a single open chain and two separate open chains.
    let block_feats = client.ok("list_features", json!({ "model": "block", "compact": false }));
    let top_chains: Vec<String> = block_feats["chains"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| {
            c["closed"] == json!(false)
                && c["start"].as_array().is_some_and(|a| (a[2].as_f64().unwrap() - 15.0).abs() < 1e-3)
                && c["end"].as_array().is_some_and(|b| (b[2].as_f64().unwrap() - 15.0).abs() < 1e-3)
        })
        .map(|c| c["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(top_chains.len() >= 4, "expected 4 top rim chains on box: {top_chains:?}");
    client.ok("edit_operation", json!({ "name": "Face", "params": { "one_way": false, "direction_angle": 0.001 } }));
    // Single open chain (`boundary.rs` `dir.is_some()` -> `open_turn = true`):
    client.ok(
        "set_operation_area",
        json!({ "operation": "Face", "area": { "open": { "picks": [{ "model": "block", "id": top_chains[0] }], "side": "inside" } } }),
    );
    let open_err1 = client.refused("generate", json!({ "name": "Face" }));
    assert!(
        open_err1.contains("Direction angle cannot be combined with an open boundary chain"),
        "single open chain must hit direction-angle refusal, got: {open_err1}"
    );
    // Two parallel open chains (`boundary.rs` `laid.is_some()` -> `open_turn = true`):
    // Pick two opposite top edges (same orientation, separated across the top face).
    let opposite = block_feats["chains"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| {
            c["closed"] == json!(false)
                && c["start"].as_array().is_some_and(|a| (a[2].as_f64().unwrap() - 15.0).abs() < 1e-3)
                && c["end"].as_array().is_some_and(|b| (b[2].as_f64().unwrap() - 15.0).abs() < 1e-3)
        })
        .filter(|c| {
            let a = c["start"].as_array().unwrap();
            let b = c["end"].as_array().unwrap();
            (a[1].as_f64().unwrap() - b[1].as_f64().unwrap()).abs() < 1e-3
        })
        .map(|c| c["id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(opposite.len(), 2, "expected 2 horizontal top rim chains: {opposite:?}");
    client.ok(
        "set_operation_area",
        json!({
            "operation": "Face",
            "area": {
                "open": {
                    "picks": [
                        { "model": "block", "id": opposite[0] },
                        { "model": "block", "id": opposite[1] }
                    ],
                    "side": "inside"
                }
            }
        }),
    );
    let open_err2 = client.refused("generate", json!({ "name": "Face" }));
    assert!(
        open_err2.contains("Direction angle cannot be combined with an open boundary chain"),
        "two-chain open boundary must hit direction-angle refusal, got: {open_err2}"
    );

    // 3. SHOULD-FIX 2 end-to-end: stock-source Face with stepover_overrun >= tool radius (3.0 and 8.0
    //    for D=6 mm / r=3 mm) must verify clean (zero gouges) and post with both one_way false & true.
    let mut stock_client = Client::new();
    stock_client.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    stock_client.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 36.0, "dz": 10.0 } }));
    stock_client.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    stock_client.ok(
        "add_operation",
        json!({
            "kind": "Face",
            "tool": "EM-0600-4FL",
            "source": "stock",
            "name": "FaceOverrun",
            "params": { "stepover_overrun": 3.0 }
        }),
    );
    for (one_way, overrun) in [(false, 3.0), (true, 3.0), (false, 8.0), (true, 8.0)] {
        stock_client.ok(
            "edit_operation",
            json!({ "name": "FaceOverrun", "params": { "one_way": one_way, "stepover_overrun": overrun } }),
        );
        stock_client.ok("generate", json!({ "name": "FaceOverrun" }));
        let ver = stock_client.ok("verify", json!({ "name": "FaceOverrun" }));
        assert!(
            ver["findings"].as_array().unwrap().is_empty(),
            "stock Face one_way={one_way} overrun={overrun} must verify clean: {ver}"
        );
        let nc = dir.join(format!("overrun-{one_way}-{overrun}.nc"));
        stock_client.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(!std::fs::read_to_string(&nc).unwrap().trim().is_empty());
    }

    // 4. #10405 end-to-end: 63.5 x 101.6 x 15.88 stock at 45 deg one-way stays tight to stock,
    //    verifies with zero findings, and posts G-code well inside 200 mm machine travel.
    stock_client.ok("set_stock", json!({ "box": { "dx": 63.5, "dy": 101.6, "dz": 15.88 } }));
    stock_client.ok(
        "edit_operation",
        json!({
            "name": "FaceOverrun",
            "params": { "stepover": 3.5, "one_way": true, "direction_angle": 45.0, "stepover_overrun": 0.0 }
        }),
    );
    stock_client.ok("generate", json!({ "name": "FaceOverrun" }));
    let ver45 = stock_client.ok("verify", json!({ "name": "FaceOverrun" }));
    assert!(ver45["findings"].as_array().unwrap().is_empty(), "45 deg clipped Face must verify clean: {ver45}");
    let nc45 = dir.join("face-45-clipped.nc");
    stock_client.ok("post", json!({ "output": nc45.display().to_string(), "post": "Fanuc" }));
    let g45 = std::fs::read_to_string(&nc45).unwrap();
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for tok in g45.split_whitespace() {
        if let Some(v) = tok.strip_prefix('X').and_then(|s| s.parse::<f64>().ok()) {
            xs.push(v);
        } else if let Some(v) = tok.strip_prefix('Y').and_then(|s| s.parse::<f64>().ok()) {
            ys.push(v);
        }
    }
    let (xlo, xhi) = (xs.iter().copied().fold(f64::INFINITY, f64::min), xs.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    let (ylo, yhi) = (ys.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    assert!(xhi - xlo < 85.0 && yhi - ylo < 125.0, "45 deg clipped G-code span must stay tight to 63.5x101.6 stock: X[{xlo:.1}, {xhi:.1}] Y[{ylo:.1}, {yhi:.1}]");

    let _ = std::fs::remove_dir_all(&dir);
}
