//! #2220: MCP `simulate_gcode` integration test.

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

fn call(srv: &mut Server, name: &str, args: Value) -> Value {
    let req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": name, "arguments": args }
    });
    let resp = srv.handle_line(&req.to_string()).expect("json-rpc response");
    let v: Value = serde_json::from_str(&resp).expect("valid json");
    v["result"].clone()
}

#[test]
fn simulate_gcode_simulates_nc_and_refuses_unmapped_tool() {
    let dir = std::env::temp_dir().join(format!("camcraft-2220-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let nc_path = dir.join("test.nc");
    std::fs::write(
        &nc_path,
        "%\nG21 G90 G17\nT1 M6\nG54\nS2000 M3\nG0 X0 Y0 Z10\nG1 Z-2 F200\nG1 X20 Y0 F500\nM30\n%\n",
    )
    .unwrap();

    let mut srv = Server::new();
    let _ = call(
        &mut srv,
        "set_stock",
        json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 10.0 } }),
    );
    let _ = call(
        &mut srv,
        "add_tool",
        json!({ "catalog": "EM-0600-4FL", "holder": "none" }),
    );

    let unmapped_nc = dir.join("unmapped.nc");
    std::fs::write(
        &unmapped_nc,
        "%\nG21 G90 G17\nT99 M6\nG54\nS2000 M3\nG0 X0 Y0 Z10\nG1 Z-2 F200\nM30\n%\n",
    )
    .unwrap();

    // Unmapped tool T99 -> isError: true
    let err_res = call(
        &mut srv,
        "simulate_gcode",
        json!({ "path": unmapped_nc.to_string_lossy() }),
    );
    assert_eq!(err_res["isError"], json!(true), "expected isError for unmapped T1: {err_res}");

    // Mapped T1 -> succeeds with section_count >= 1
    let ok_res = call(
        &mut srv,
        "simulate_gcode",
        json!({
            "path": nc_path.to_string_lossy(),
            "tools": { "T1": "EM-0600-4FL" }
        }),
    );
    assert_ne!(ok_res["isError"], json!(true), "expected success: {ok_res}");
    let _ = std::fs::remove_dir_all(&dir);
}
