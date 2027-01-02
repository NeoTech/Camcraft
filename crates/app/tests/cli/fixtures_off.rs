//! #10170: `process` and the MCP tools hold a program with a fixture of another setup where a
//! setup cuts, and name it. One explicit answer in the call lets it post; there is no default.
//! Provenance: our own tests over our own command line and tools.

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, ActivateSetup, CreateSetup, GenerateOperation, InsertAccessory};
use camcraft_app::geometry::Point3;
use camcraft_app::mcp::Server;
use camcraft_app::schema::Location;
use serde_json::{Value, json};

use super::*;

/// The facing job of the suite, and a block of Setup2 up through its stock.
fn job(tag: &str) -> PathBuf {
    job_with(tag, 25.0)
}

/// The same with a block from Z0 up to this height. The cut is at Z19.5.
fn job_with(tag: &str, height: f64) -> PathBuf {
    let world = fixture_proj();
    let mut h = History::default();
    for name in ["Setup1", "Setup2"] {
        if camcraft_app::setup::def_of(&world, name).is_none() {
            h.execute(&world, CreateSetup::new(&world, Some(name), None).expect(name));
        }
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let block = Accessory::Block { length: 10.0, width: 10.0, height };
    let place = AccessoryPlacement::At(Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() });
    h.execute(&world, InsertAccessory::new(&world, &block, Some("Setup2"), place).expect("the block"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("the path"));
    let path = tmp(tag, "camproj");
    std::fs::write(&path, project::save_text(&world).expect("save")).expect("write");
    path
}

const QUESTION: &str = "stand where Setup1 cuts, or close to it";

#[test]
fn the_process_lane_needs_one_explicit_answer() {
    let (path, nc) = (job("fixtures-off"), tmp("fixtures-off", "nc"));
    let run = |more: &[&str]| {
        let mut args = vec!["process", path.to_str().expect("utf-8"), "-o", nc.to_str().expect("utf-8")];
        args.extend(more);
        let o = cli_str(&args);
        (code(&o), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let (end, why) = run(&[]);
    assert!(end == 1 && why.contains(QUESTION) && why.contains("--fixtures-off <setup>") && !nc.exists(), "{end}: {why}");
    let (end, why) = run(&["--fixtures-off", "Setup2"]);
    assert!(end == 1 && why.contains("Setup2") && !nc.exists(), "an answer of another setup: {end}: {why}");
    let (end, why) = run(&["--fixtures-off"]);
    assert!(end == 2 && !nc.exists(), "no name of a setup: {end}: {why}");
    let (end, why) = run(&["--fixtures-off", "Setup1"]);
    assert!(end == 0 && nc.exists(), "{end}: {why}");
    // The report names each fixture that the yes covered, with a program and without one. With no yes it has no such key.
    for (more, named) in [(&["--fixtures-off", "Setup1", "-o", nc.to_str().expect("utf-8")][..], true), (&["--fixtures-off", "Setup1"], true), (&[], false)] {
        let mut args = vec!["process", path.to_str().expect("utf-8")];
        args.extend(more);
        let out = String::from_utf8_lossy(&cli_str(&args).stdout).into_owned();
        let report: Value = out.lines().rev().find_map(|l| serde_json::from_str(l).ok()).expect("the report");
        let off = &report["fixtures_off"];
        assert_eq!(off.is_array(), named, "{report}");
        assert!(!named || (off[0]["setup"] == json!("Setup1") && off[0]["fixtures"][0]["setup"] == json!("Setup2") && off[0]["fixtures"][0]["fixture"].is_string()), "{off}");
    }
    for p in [path, nc] {
        let _ = std::fs::remove_file(p);
    }
}

fn call(s: &mut Server, name: &str, args: Value) -> Result<Value, String> {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let result = s.handle(&msg).expect("a response")["result"].clone();
    if result["isError"] == json!(true) { Err(result["content"][0]["text"].as_str().unwrap_or_default().to_owned()) } else { Ok(result["structuredContent"].clone()) }
}

#[test]
fn the_mcp_tool_needs_a_stated_yes_or_no() {
    let (path, nc) = (job("fixtures-off-mcp"), tmp("fixtures-off-mcp", "nc"));
    let mut s = Server::new();
    call(&mut s, "open_project", json!({ "path": path })).expect("open");
    let post = |s: &mut Server| call(s, "post", json!({ "output": nc }));
    let why = post(&mut s).expect_err("held");
    assert!(why.contains(QUESTION) && !nc.exists(), "{why}");
    for (args, says) in [(json!({ "setup": "Setup1" }), "off"), (json!({ "off": true }), "setup"), (json!({ "setup": "Setup9", "off": true }), "Setup9"), (json!({ "setup": "Setup2", "off": true }), "Setup2")] {
        let why = call(&mut s, "confirm_fixtures_off", args).expect_err("not an answer");
        assert!(why.contains(says), "{why}");
    }
    let answer = |s: &mut Server, off: bool| call(s, "confirm_fixtures_off", json!({ "setup": "Setup1", "off": off })).expect("an answer");
    let no = answer(&mut s, false);
    assert_eq!((&no["changed"], no["fixtures"].as_array().map(Vec::len)), (&json!(false), Some(1)), "{no}");
    assert!(post(&mut s).is_err() && !nc.exists(), "no is no");
    let yes = answer(&mut s, true);
    assert_eq!((&yes["changed"], &yes["fixtures"][0]["setup"]), (&json!(true), &json!("Setup2")), "{yes}");
    assert_eq!(answer(&mut s, true)["changed"], json!(false), "the same answer again");
    post(&mut s).expect("posts after the yes");
    std::fs::remove_file(&nc).expect("the program");
    assert_eq!(answer(&mut s, false)["changed"], json!(true));
    assert!(post(&mut s).is_err() && !nc.exists(), "the yes is taken back");
    call(&mut s, "undo", json!({})).expect("undo");
    post(&mut s).expect("the undo gives the yes back");
    for p in [path, nc] {
        let _ = std::fs::remove_file(p);
    }
}

/// The block ends 9.5 mm under the cut. An option that is given for one run has the same answer as the
/// defaults of the post: the question, on the command line and in the preview.
#[test]
fn an_option_of_one_run_asks_as_the_program_with_none() {
    let (path, nc) = (job_with("fixtures-off-option", 10.0), tmp("fixtures-off-option", "nc"));
    for more in [&[][..], &["--post-option", "optionalStop=true"]] {
        let mut args = vec!["process", path.to_str().expect("utf-8"), "-o", nc.to_str().expect("utf-8")];
        args.extend(more);
        let o = cli_str(&args);
        let why = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(code(&o) == 1 && why.contains(QUESTION) && !nc.exists(), "{more:?}: {why}");
    }
    let source = camcraft_app::posting::builtin_post_text("Fanuc").expect("the post");
    let mut s = Server::new();
    call(&mut s, "open_project", json!({ "path": path })).expect("open");
    for args in [json!({ "source": source }), json!({ "source": source, "post_options": { "optionalStop": true } })] {
        let why = call(&mut s, "preview_post", args.clone()).map_or_else(|why| why, |v| v.to_string());
        assert!(why.contains(QUESTION), "{}: {why}", args["post_options"]);
    }
    let _ = std::fs::remove_file(path);
}

/// A live call: the window shows the question with each fixture, and the yes of the person runs for that
/// question only. An approval that showed no question gives no yes.
#[test]
fn an_approved_live_yes_is_for_the_fixtures_that_the_window_showed() {
    use camcraft_app::mcp::{ApprovalWindow, ApprovedCall, LiveApproval, LiveGate, LiveOptions, Verdict, answer_live_with};
    let path = job("fixtures-off-live");
    let args = json!({ "setup": "Setup1", "off": true });
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "confirm_fixtures_off", "arguments": args } }).to_string();
    for changed in [false, true] {
        let world = new_world();
        let mut h = History::default();
        project::load(&world, &path).expect("open");
        let stored = |world: &World| camcraft_app::setup::def_of(world, "Setup1").expect("Setup1").fixtures_off.map(|m| m.len());
        let run = |world: &World, h: &mut History, approved| {
            let options = LiveOptions { gate: LiveGate { approved, auto_approve_non_critical: true }, ..Default::default() };
            answer_live_with(world, h, None, &line, &options).reply.expect("an answer")
        };
        // No approval, and one with no question in it.
        for approved in [None, Some(ApprovedCall::new("confirm_fixtures_off", args.clone()))] {
            let said = run(&world, &mut h, approved);
            assert!(said.contains("\"isError\":true") && stored(&world).is_none(), "{said}");
        }
        let mut window = LiveApproval::default();
        let now = camcraft_app::clock::Instant::now();
        let gate = |window: &mut LiveApproval, world: &World| window.gate(&line, &ApprovalWindow { document: None, base: None, world: Some(world), can_ask: true }, now);
        assert!(matches!(gate(&mut window, &world), Verdict::Answer(Some(_))), "it waits for the person");
        let request = window.pending().expect("a request");
        assert!(request.lines().iter().any(|l| l.contains(QUESTION) && l.contains("(Setup2)")), "{:?}", request.lines());
        let serial = request.serial();
        assert!(window.approve(serial, None, now));
        if changed {
            let block = Accessory::Block { length: 10.0, width: 10.0, height: 25.0 };
            let place = AccessoryPlacement::At(Location { pos: Point3::new(12.0, 0.0, 0.0), ..Default::default() });
            h.execute(&world, InsertAccessory::new(&world, &block, Some("Setup2"), place).expect("another block"));
        }
        let Verdict::Run(approved) = gate(&mut window, &world) else { panic!("the approval is there") };
        let said = run(&world, &mut h, approved);
        assert_eq!(stored(&world), (!changed).then_some(1), "{said}");
        assert_eq!(said.contains("not the one that the window showed"), changed, "{said}");
    }
    let _ = std::fs::remove_file(path);
}
