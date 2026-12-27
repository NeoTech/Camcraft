//! #4890: Thread on the V2 path planner beside the old planner: an M8 hole
//! comes out with the same thread (a boss: `planner_compare_thread_boss.rs`),
//! the existing checks and the stock simulation pass the V2 path, and the post holds it on each route: the app
//! (window), the script, the CLI and the MCP. V2 is off by default. The laws
//! of the moves are in `machining2d/thread_v2_tests.rs`.
//! Provenance: our own tests, specced from the "Done means" of the issue.
//!
//! Gate map (#4890): covers app::operation (generate/v2, generate/v2/thread,
//! planner_choice), app::posting (posting_review), app::script, app::mcp, app::cli.

#[path = "../thread_support/mod.rs"]
mod thread_support;
#[path = "planner_compare_thread_boss.rs"]
mod boss_tests;

use std::path::Path;
use std::process::Command;

use camcraft_app::cl::{ThreadHand, Toolpath};
use camcraft_app::commands::{EditOperationParams, GenerateOperation, History};
use camcraft_app::operation::planner_choice::{DEBUG_V2_PATHS, Planner, planner_choice, planner_env_override, set_planner_choice};
use camcraft_app::operation::{OpParams, OpStatus, status_of};
use camcraft_app::posting::{self, refusal, verification_gate};
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::world::new_world;
use camcraft_app::{mcp, model, project, script};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use thread_support::*;

const OP: &str = "Thread1";

fn hold() -> String {
    format!("{OP}: the path is experimental ({DEBUG_V2_PATHS}) and cannot be posted - turn {DEBUG_V2_PATHS} off and generate again")
}

fn replan(world: &World, h: &mut History, v2: bool) -> Result<Toolpath, String> {
    set_planner_choice(world, v2);
    h.execute(world, GenerateOperation::new(world, OP).map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, OP).expect("op");
    Ok(model::toolpath_of(world, &e).expect("a path").path)
}

/// The tap-drilled M8 hole, its thread planned by the old planner.
fn m8(tool: &str) -> (World, History, Toolpath) {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = world_with(R_M8, &[(tool, catalog_tool(tool))]);
    let pitch = (tool == SINGLE).then_some(1.25);
    let old = make(&world, &mut h, tool, thread(R_M8, pitch, ThreadHand::Right, true));
    (world, h, old)
}

/// The largest distance of a tooth from the axis at the origin.
fn reach(path: &Toolpath) -> f64 {
    path.moves.iter().filter(|m| m.arc.is_some()).map(|m| m.to.x.hypot(m.to.y) + 3.0).fold(0.0, f64::max)
}

#[test]
fn v2_thread_cuts_the_thread_of_the_old_planner_and_is_held() {
    for tool in [MULTI, SINGLE] {
        let (world, mut h, old) = m8(tool);
        assert!(!planner_choice(&world), "V2 is off by default");
        assert!(!old.notes.iter().any(|n| n.contains("experimental")), "the default path is the old one: {:?}", old.notes);
        assert_clean(&world);
        let path = replan(&world, &mut h, true).expect("v2 generates");
        assert!(path.notes.iter().any(|n| n.contains("deg of tool contact")), "{:?}", path.notes);
        assert!((reach(&path) - reach(&old)).abs() < 1e-5, "{tool}: {} and {}", reach(&path), reach(&old));
        assert!(path.moves.iter().all(|m| m.to.z >= FLOOR - 1e-6), "the tip keeps the blind floor");
        // Each check of the old path runs on the V2 path: only the hold stands.
        assert_eq!(blocking(&world), Vec::<String>::new(), "the generator's own verdict");
        assert_eq!(verification_gate(&world), vec![hold()]);
        let sim = simulate_document(&world).expect("the program simulates");
        assert_eq!(sim.dev.gouge_cells, 0, "worst {:.3} mm at {:?}", sim.dev.max_gouge, sim.dev.max_gouge_at);
        assert_eq!(replan(&world, &mut h, false).expect("v1 again").moves, old.moves, "the old planner does not change");
        assert_eq!(verification_gate(&world), Vec::<String>::new());
    }
}

#[test]
fn v2_thread_judges_the_open_hole_and_the_stamp_counts_it() {
    let (world, mut h) = bare_world(R_M8, &[(MULTI, catalog_tool(MULTI))]);
    let params = thread(R_M8, None, ThreadHand::Left, false);
    assert!(Planner { env: None, v2: true }.plans_v2(&params) && !Planner { env: None, v2: false }.plans_v2(&params));
    // No drill ran ahead: the hole is solid, under V2 too.
    let op = camcraft_app::commands::CreateOperation::new(&world, OP, MULTI, camcraft_app::operation::SrcRef::Entity("disc".into()), params);
    h.execute(&world, op.expect("create"));
    let (old, new) = (replan(&world, &mut h, false).expect_err("v1"), replan(&world, &mut h, true).expect_err("v2"));
    assert_eq!(old, new, "the same judge refuses the two paths");
    // A left-hand thread by conventional milling plans in the drilled hole.
    let (world, mut h, _) = m8(MULTI);
    let left = thread(R_M8, None, ThreadHand::Left, false);
    h.execute(&world, EditOperationParams::new(&world, OP, left).expect("edit"));
    regen_paired(&world, &mut h, "Drill1");
    let path = replan(&world, &mut h, true).expect("v2 plans a left-hand thread");
    assert!(path.moves.iter().any(|m| ThreadHand::of_move(m) == Some(ThreadHand::Left)));
    let e = model::find_by_name(&world, OP).expect("op");
    assert_eq!(status_of(&world, &e), OpStatus::Ok);
    set_planner_choice(&world, false);
    assert_eq!(status_of(&world, &e), OpStatus::Stale, "the V2 path is not the path of the old planner");
}

fn assert_held(route: &str, text: &str) {
    assert!(text.contains(&hold()), "{route}: not the V2 hold: {text}");
}

fn call(server: &mut mcp::Server, name: &str, args: Value) -> (bool, String) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a response");
    let result = &reply["result"];
    (result["isError"] == json!(true), result["content"][0]["text"].as_str().unwrap_or_default().to_owned())
}

fn cli(file: &Path, nc: &Path, planner: Option<&str>) -> (bool, String) {
    let mut run = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"));
    run.args(["process", &file.display().to_string(), "--cps", "Fanuc", "-o", &nc.display().to_string()]).env_remove("CAMCRAFT_PLANNER");
    if let Some(p) = planner {
        run.env("CAMCRAFT_PLANNER", p);
    }
    let out = run.output().expect("the CLI runs");
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout)))
}

/// The condition of the issue: a V2 Thread is held on the app, the script, the
/// CLI and the MCP route, and no route writes NC text.
#[test]
fn a_v2_thread_is_held_on_each_of_the_four_routes() {
    let (world, mut h, _) = m8(MULTI);
    replan(&world, &mut h, true).expect("v2 generates");
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("thread.camproj");
    project::save(&world, &file).expect("save");
    let nc = dir.path().join("out.nc");
    // 1. The app: one program and one file for each operation, by the window.
    assert_held("program", &posting::post_mounts(&world, &nc).expect_err("held"));
    assert_held("window", &refusal::post_mounts(&world, &nc).expect_err("held").reason);
    assert_held("each operation", &refusal::post_per_op(&world, dir.path(), "prog").expect_err("held").reason);
    // The saved path is held in a world that never had the switch on.
    let opened = new_world();
    project::load(&opened, &file).expect("open");
    assert!(!planner_choice(&opened));
    assert_held("opened again", &posting::post_mounts(&opened, &nc).expect_err("held"));
    // 2. The script.
    let run = script::run(&format!(
        "cam.load({}); cam.post({{ to: {}, cps: \"Fanuc\" }})",
        json!(file.to_string_lossy()),
        json!(nc.to_string_lossy())
    ));
    assert!(!run.ok, "the script post is refused: {:?}", run.result);
    assert_held("script", &run.errors.join("\n"));
    // 3. The MCP.
    let mut server = mcp::Server::new();
    let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    server.handle(&init).expect("initialize");
    let (refused, text) = call(&mut server, "open_project", json!({ "path": file.to_string_lossy() }));
    assert!(!refused, "{text}");
    let (refused, text) = call(&mut server, "post", json!({ "output": nc.to_string_lossy(), "post": "Fanuc" }));
    assert!(refused, "the MCP post is refused: {text}");
    assert_held("mcp", &text);
    // 4. The CLI, told to plan with V2: it generates the path and holds it.
    let (ok, text) = cli(&file, &nc, Some("new"));
    assert!(!ok, "the CLI under V2 posts nothing: {text}");
    assert_held("cli", &text);
    let left: Vec<_> = std::fs::read_dir(dir.path()).expect("dir").map(|e| e.expect("entry").path()).filter(|p| *p != file).collect();
    assert!(left.is_empty(), "a held post writes no NC text: {left:?}");
    // With its default planner the CLI plans the thread again and posts that path.
    let (ok, text) = cli(&file, &nc, None);
    assert!(ok && nc.is_file() && !text.contains(&hold()), "a program of the old planner: {text}");
    assert!(text.contains("\"planner\":\"v1\"") && !text.contains("\"planner\":\"v2\"") && !text.contains("\"experimental\":true"), "{text}");
}

#[test]
fn v2_thread_refuses_an_impossible_thread_by_the_same_door() {
    // The teeth of a multi-form mill reach the top from below; the one tooth
    // of a single-form mill has to run out above it.
    let (world, mut h, _) = m8(SINGLE);
    let mut deep = thread(R_M8, Some(1.25), ThreadHand::Right, true);
    if let OpParams::Thread { retract_z, .. } = &mut deep {
        *retract_z = Some(camcraft_app::operation::Height::fixed(TOP));
    }
    h.execute(&world, EditOperationParams::new(&world, OP, deep).expect("edit"));
    let e = replan(&world, &mut h, true).expect_err("the run-out stands above the retract plane");
    assert!(e.contains("V2 thread") && e.contains("raise the plane"), "{e}");
}
