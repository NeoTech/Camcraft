//! #5911: the setup sheet as a PDF. Pinned: the file is a valid PDF (header,
//! cross-reference offsets, trailer); it holds the sheet text of each
//! setup; the numbered steps are an option, come from the project data
//! (tool, work offset, operations), and a setup with no such data gets none
//! and no invented step; the MCP tool writes the same bytes and refuses an
//! unwriteable path by name.
//! Provenance: our own tests over our own writer; the file structure is
//! checked against ISO 32000-1 section 7.5.
//!
//! Gate map: covers app::setup_sheet, app::mcp, app::commands, app::world.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::commands::{
    ActivateSetup, AddTool, CommandError, CreateOperation, CreateSetup, GenerateOperation, History, SetStock,
    SetWcsOrigin,
};
use camcraft_app::geometry::{Point3, IDENTITY_Q};
use camcraft_app::mcp::Server;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_sheet::{pdf::render_pdf, pdf_writer};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: IDENTITY_Q }
}

fn catalog_tool(name: &str) -> Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog entry")
}


/// Face parameters for the 60x60x20 box stock with a 4 mm cutter - the
/// same fixture the operations tests face on.
fn face_params() -> OpParams {
    OpParams::Face { holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn box_stock(world: &World, history: &mut History, dx: f64, dy: f64, dz: f64) {
    let cmd = SetStock::new(world, StockShape::Box { dx, dy, dz }, Location::default());
    history.execute(world, cmd.expect("box stock"));
}

fn add_tool(world: &World, history: &mut History, name: &str) {
    let cmd = AddTool::new(world, name, catalog_tool(name));
    history.execute(world, cmd.expect("catalog tool"));
}

fn create_face(world: &World, history: &mut History, name: &str, cut_z: f64) {
    let mut params = face_params();
    if let OpParams::Face { cut_z: c, .. } = &mut params {
        *c = Height::fixed(cut_z);
    }
    let cmd = CreateOperation::new(world, name, "EM-0400-2FL", SrcRef::Stock, params);
    history.execute(world, cmd.expect("create face op"));
    let cmd = GenerateOperation::new(world, name).expect("generate face op");
    history.execute(world, cmd);
}

fn run(
    world: &World,
    history: &mut History,
    cmd: Result<impl camcraft_app::commands::Command + 'static, CommandError>,
    what: &str,
) {
    history.execute(world, cmd.unwrap_or_else(|e| panic!("{what}: {e:?}")));
}

/// Stock, tool, one materialized setup and one private one, the private
/// stock set to the same 60x60x20 box at the same spot: the pair every
/// sheet law is judged against (from `tests/setups.rs`).
fn two_setup_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    add_tool(&world, &mut history, "EM-0400-2FL");
    run(
        &world,
        &mut history,
        CreateSetup::new(&world, None, None),
        "materialize",
    );
    run(
        &world,
        &mut history,
        CreateSetup::new(&world, None, None),
        "second setup",
    );
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    (world, history)
}


fn text(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}

/// The offset that follows `marker` (a line) in `s`.
fn number_after(s: &str, marker: &str) -> usize {
    let at = s.rfind(marker).unwrap_or_else(|| panic!("no {marker}"));
    s[at + marker.len()..].trim_start().lines().next().unwrap_or("").trim().parse().expect("a number")
}

/// A PDF of the form the writer promises: header, every object where the
/// cross-reference table says, startxref at the table, the trailer size.
fn assert_valid(bytes: &[u8]) -> usize {
    let s = text(bytes);
    assert!(s.starts_with("%PDF-1.4\n") && s.ends_with("%%EOF\n"));
    let xref = number_after(&s, "startxref");
    assert!(s[xref..].starts_with("xref\n"), "startxref does not point at the table");
    let table: Vec<&str> = s[xref..].lines().skip(1).collect();
    let count: usize = table[0].split(' ').nth(1).expect("count").parse().expect("count");
    assert_eq!(table[1], "0000000000 65535 f ");
    for n in 1..count {
        let row = table[1 + n];
        assert_eq!(row.len(), 19, "20-byte rows: {row:?}");
        let off: usize = row[..10].parse().expect("offset");
        assert!(s[off..].starts_with(&format!("{n} 0 obj\n")), "object {n} is not at {off}");
    }
    assert!(s.contains(&format!("/Size {count} /Root 1 0 R")), "{s}");
    count
}

#[test]
fn the_writer_makes_a_valid_pdf_of_one_page_and_of_many() {
    let one = pdf_writer::build(&["A (line) with \\ and \u{e9} and \u{2603}".to_string()]);
    // catalog, tree, font, one page and its stream.
    assert_eq!(assert_valid(&one), 5 + 1);
    let s = text(&one);
    assert!(s.contains("(A \\(line\\) with \\\\ and \\351 and ?) '"), "{s}");
    let long = "x\n".repeat(150);
    let many = pdf_writer::build(&[long, "second section".to_string()]);
    // 150 lines are 3 pages of 66, and the next section starts a page.
    assert_eq!(assert_valid(&many), 3 + 2 * 4 + 1);
    assert!(text(&many).contains("/Count 4"));
    assert_eq!(assert_valid(&pdf_writer::build(&[])), 5 + 1, "an empty document has one empty page");
}

fn world_with_ops() -> (World, History) {
    let (world, mut history) = two_setup_world();
    run(&world, &mut history, SetWcsOrigin::new(&world, at(10.0, 0.0, 5.0)), "place offset");
    run(&world, &mut history, ActivateSetup::new(&world, Some("Setup1")), "Setup1 active");
    create_face(&world, &mut history, "F1", 19.5);
    (world, history)
}

#[test]
fn the_pdf_holds_the_sheet_and_the_steps_only_when_asked() {
    let (world, _history) = world_with_ops();
    let plain = render_pdf(&world, false);
    assert_valid(&plain);
    let s = text(&plain);
    assert!(s.contains("SETUP SHEET - Setup1") && s.contains("SETUP SHEET - Setup2"), "{s}");
    assert!(!s.contains("STEPS FOR A NEW OPERATOR"), "the steps are off by default");
    let detailed = render_pdf(&world, true);
    assert_valid(&detailed);
    let d = text(&detailed);
    assert!(d.contains("STEPS FOR A NEW OPERATOR"), "{d}");
    // From the data: the tool, its diameter, the operation and the offset.
    assert!(d.contains("1. Load tool EM-0400-2FL:"), "{d}");
    assert!(d.contains("diameter 4.000 mm"), "{d}");
    assert!(d.contains("Run F1 with tool EM-0400-2FL. Estimated time"), "{d}");
}

#[test]
fn a_setup_without_the_data_gets_no_step() {
    // Setup2 has a tool in the document but no operation: no tool row, no
    // operation step. Its work offset is placed, so that step stays.
    let (world, _history) = world_with_ops();
    let d = text(&render_pdf(&world, true));
    let setup2 = &d[d.find("SETUP SHEET - Setup2").expect("Setup2 section")..];
    assert!(!setup2.contains("Load tool") && !setup2.contains("Run "), "{setup2}");
    // A document with no setup, tool or operation: the sheet, and no steps.
    let empty = text(&render_pdf(&new_world(), true));
    assert!(empty.contains("SETUP SHEET"), "{empty}");
    assert!(!empty.contains("STEPS FOR A NEW OPERATOR"), "{empty}");
}

#[test]
fn the_mcp_tool_writes_the_same_bytes_and_refuses_a_bad_path_by_name() {
    let dir = std::env::temp_dir().join(format!("camcraft-sheet-pdf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let mut s = Server::new();
    s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    let call = |s: &mut Server, id: i64, args: Value| {
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "export_setup_sheet_pdf", "arguments": args } });
        let r = s.handle(&msg).expect("a reply")["result"].clone();
        let err = r["isError"] == json!(true);
        (err, if err { r["content"][0]["text"].clone() } else { r["structuredContent"].clone() })
    };
    let file = dir.join("sheet.pdf");
    let (err, body) = call(&mut s, 1, json!({ "path": file.display().to_string(), "detailed_steps": true }));
    assert!(!err, "{body}");
    let bytes = std::fs::read(&file).expect("file");
    assert_valid(&bytes);
    assert_eq!(body["bytes"], json!(bytes.len()));
    let (err, msg) = call(&mut s, 2, json!({ "path": dir.join("no/such/dir/x.pdf").display().to_string() }));
    assert!(err && msg.as_str().is_some_and(|m| m.contains("setup sheet PDF not written")), "{msg}");
    let (err, msg) = call(&mut s, 3, json!({ "path": file.display().to_string(), "detailed_steps": "yes" }));
    assert!(err && msg.as_str().is_some_and(|m| m.contains("detailed_steps")), "{msg}");
    let _ = std::fs::remove_dir_all(&dir);
}
