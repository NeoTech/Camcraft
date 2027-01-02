//! #9836 (r5083669243): a held tool edit skips an operation only when its
//! effective speed, judged feed, running open-feed pair, and chip-load tool
//! inputs are all unchanged. Split out of `edit_tool_spindle_hold.rs` to keep
//! test files under 400 lines.
//!
//! Gate map: in the `mcp` suite (crates/app/tests/mcp.rs); covers
//! app::commands::tool (ChangeTool) and app::open_feeds.

use camcraft_app::commands::{
    AddTool, ChangeTool, CreateOperation, History, LoadMachine, SetStock, SetWorkMaterial,
};
use camcraft_app::machine::Machine;
use camcraft_app::model;
use camcraft_app::open_feeds::{self, OpenFeeds};
use camcraft_app::operation::{Height, KindInfo, OpParams, SrcRef, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn hold_world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(10_000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "hold.mch".into(), Some(machine)).expect("machine"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Aluminium6061)).expect("material"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"),
    );
    (world, h)
}

fn end_mill_3mm(rpm: f64, feed: f64) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    Tool {
        diameter: 3.0,
        tool_material: Some(ToolMaterial::Carbide),
        flutes: Some(2),
        rpm,
        feed,
        cutting: vec![],
        ..base
    }
}

fn face_params(feed: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn kind_params(matches: fn(&OpParams) -> bool, feed: f64, plunge_feed: f64) -> OpParams {
    let idx = (0..KindInfo::ALL.len()).find(|i| matches(&seed_params(*i))).expect("kind");
    let mut p = seed_params(idx);
    open_feeds::put(&mut p, (feed, plunge_feed));
    p
}

/// #9836 (r5083669243): a held tool edit that leaves an operation's effective
/// speed, feed, and chip-load tool inputs unchanged is accepted instead of
/// refusing with a speed no machine held.
#[test]
fn spindle_hold_noop_edit_is_accepted() {
    let (world, mut h) = hold_world();
    let row = CuttingRow::plain(None, 8_000.0, 450.0);
    // Start at numbers distinct from both 8000/450 and 10000/301, then store the
    // Unknown row explicitly beside S10000 F301 (otherwise AddTool seeds from it
    // and canonicalizes it away, or follow_running treats it as an untouched derived row).
    let initial = end_mill_3mm(9_000.0, 300.0);
    h.execute(&world, AddTool::new(&world, "Noop", initial.clone()).expect("add"));
    let seeded = Tool { rpm: 10_000.0, feed: 301.0, cutting: vec![row], ..initial };
    h.execute(&world, ChangeTool::new(&world, "Noop", seeded).expect("store unknown row"));
    let before = model::tool_of(&world, &model::find_by_name(&world, "Noop").expect("tool")).expect("definition");
    assert_eq!((before.rpm, before.feed), (10_000.0, 301.0), "precondition: running numbers S10000 F301");
    assert_eq!(before.cutting, vec![row], "precondition: stored Unknown row S8000 F450");
    h.execute(&world, CreateOperation::new(&world, "Face1", "Noop", SrcRef::Stock, face_params(450.0)).expect("op"));

    // Editing 10000 -> 12000 holds back to 10000; the stored Unknown row stays 8000 / 450.
    let cmd = ChangeTool::new(&world, "Noop", Tool { rpm: 12_000.0, ..before.clone() })
        .expect("no-op edit must be accepted");
    assert!(cmd.hold_note().is_some(), "hold fired on 12000 -> 10000");
    assert!(cmd.unchanged(), "held edit changes nothing");
    h.execute(&world, cmd);
    let stored = model::tool_of(&world, &model::find_by_name(&world, "Noop").expect("tool")).expect("definition");
    assert_eq!(stored.rpm, 10_000.0, "held speed stays 10000");
    assert_eq!(stored.cutting, vec![row], "stored Unknown row stays 8000 / 450");

    // Changing flutes, tool material, or diameter in the same held edit must NOT
    // skip chip_load_refusal even when effective (rpm, feed) stays (8000, 450).
    let one_flute = Tool { rpm: 12_000.0, flutes: Some(1), ..before.clone() };
    assert!(ChangeTool::new(&world, "Noop", one_flute).is_err(), "12000 + 1 flute must be refused");
    let hss = Tool { rpm: 12_000.0, tool_material: Some(ToolMaterial::Hss), ..before.clone() };
    assert!(ChangeTool::new(&world, "Noop", hss).is_err(), "12000 + HSS must be refused");
    let smaller = Tool { rpm: 12_000.0, diameter: 1.5, ..before };
    assert!(ChangeTool::new(&world, "Noop", smaller).is_err(), "12000 + D1.5 must be refused");
}

/// #9836 (test row 4): a no-op held edit on a Face without a given feed
/// (`open_feeds`) is accepted when its running feed pair stays unchanged.
#[test]
fn spindle_hold_noop_face_with_open_feeds_is_accepted() {
    let (world, mut h) = hold_world();
    let row = CuttingRow::plain(None, 8_000.0, 450.0);
    let initial = end_mill_3mm(9_000.0, 300.0);
    h.execute(&world, AddTool::new(&world, "OpenNoop", initial.clone()).expect("add"));
    let seeded = Tool { rpm: 10_000.0, feed: 301.0, cutting: vec![row], ..initial };
    h.execute(&world, ChangeTool::new(&world, "OpenNoop", seeded).expect("store unknown row"));
    let before = model::tool_of(&world, &model::find_by_name(&world, "OpenNoop").expect("tool")).expect("definition");
    h.execute(&world, CreateOperation::new(&world, "OpenFace", "OpenNoop", SrcRef::Stock, face_params(1200.0)).expect("face"));
    let face_e = model::find_by_name(&world, "OpenFace").expect("face entity");
    open_feeds::set(&world, &face_e, OpenFeeds::BOTH);
    let cmd = ChangeTool::new(&world, "OpenNoop", Tool { rpm: 12_000.0, ..before })
        .expect("no-op held edit on open Face must be accepted");
    assert!(cmd.hold_note().is_some(), "hold fired on 12000 -> 10000");
    assert!(cmd.unchanged(), "held edit changes nothing");
}

/// #9836 review BLOCKER 1: on non-Face milling operations with `open_feeds`,
/// `stored.params` does not move on a tool edit, so the no-op guard must also
/// compare `open_feeds::with_tool` before skipping.
#[test]
fn spindle_hold_open_non_face_refuses_when_running_feed_changes() {
    let (world, mut h) = hold_world();
    h.execute(&world, AddTool::new(&world, "Pkt", end_mill_3mm(10_000.0, 400.0)).expect("add"));
    let before = model::tool_of(&world, &model::find_by_name(&world, "Pkt").expect("tool")).expect("definition");
    let pocket = kind_params(|p| matches!(p, OpParams::Pocket { .. }), 1200.0, 300.0);
    h.execute(&world, CreateOperation::new(&world, "OpenPocket", "Pkt", SrcRef::Stock, pocket).expect("pocket"));
    let pkt_e = model::find_by_name(&world, "OpenPocket").expect("pocket entity");
    open_feeds::set(&world, &pkt_e, OpenFeeds::BOTH);
    let running = model::operation_of(&world, &pkt_e).expect("running pocket");
    assert_eq!(open_feeds::pair(&running.params), Some((400.0, 100.0)), "precondition: runs tool feed");

    // True no-op: held speed lands at 10000 and running feed pair stays (400, 100).
    let noop = ChangeTool::new(&world, "Pkt", Tool { rpm: 12_000.0, ..before.clone() })
        .expect("no-op held edit on open Pocket must be accepted");
    assert!(noop.hold_note().is_some(), "hold fired on 12000 -> 10000");
    assert!(noop.unchanged(), "held edit changes nothing");

    // Raising the tool feed from 400 to 900 (or by 1e-6) changes the running feed
    // and must be refused instead of skipped.
    let err = ChangeTool::new(&world, "Pkt", Tool { rpm: 12_000.0, feed: 900.0, ..before.clone() })
        .err()
        .expect("S12000 F900 must be refused on open Pocket")
        .to_string();
    assert!(err.contains("has the stored feed 1200") && err.contains("0.0600"), "unexpected error: {err}");
    assert!(
        ChangeTool::new(&world, "Pkt", Tool { rpm: 12_000.0, feed: 400.000001, ..before.clone() }).is_err(),
        "even a tiny feed rise must not skip chip_load_refusal"
    );

    // Raising the material cutting row must also be refused.
    let raised_row = CuttingRow::plain(Some(WorkMaterial::Aluminium6061), 12_000.0, 900.0);
    assert!(
        ChangeTool::new(&world, "Pkt", Tool { cutting: vec![raised_row], ..before.clone() }).is_err(),
        "raised Aluminium6061 row must be refused on open Pocket"
    );

    // Plunge-only open feed: given cutting feed 600 with open plunge must also
    // refuse when the tool feed edit raises the running plunge feed (100 -> 150).
    let given_cut = kind_params(|p| matches!(p, OpParams::Pocket { .. }), 600.0, 300.0);
    h.execute(&world, CreateOperation::new(&world, "OpenPlunge", "Pkt", SrcRef::Stock, given_cut).expect("op"));
    let op_e = model::find_by_name(&world, "OpenPlunge").expect("entity");
    open_feeds::set(&world, &op_e, OpenFeeds { feed: false, plunge_feed: true });
    let running_plunge = model::operation_of(&world, &op_e).expect("running");
    assert_eq!(open_feeds::pair(&running_plunge.params), Some((600.0, 100.0)), "precondition: open plunge");
    assert!(
        ChangeTool::new(&world, "Pkt", Tool { rpm: 12_000.0, feed: 900.0, ..before }).is_err(),
        "open plunge rise (100 -> 150) must be refused"
    );
}

/// #9836 review BLOCKER 1: a given-feed Pocket paired with an open Contour on
/// the same tool must still refuse when the edit raises the Contour's running feed.
#[test]
fn spindle_hold_given_pocket_beside_open_contour_refuses_when_contour_feed_rises() {
    let (world, mut h) = hold_world();
    h.execute(&world, AddTool::new(&world, "Shared", end_mill_3mm(10_000.0, 400.0)).expect("add"));
    let before = model::tool_of(&world, &model::find_by_name(&world, "Shared").expect("tool")).expect("definition");
    let given_pocket = kind_params(|p| matches!(p, OpParams::Pocket { .. }), 600.0, 150.0);
    h.execute(&world, CreateOperation::new(&world, "GivenPocket", "Shared", SrcRef::Stock, given_pocket).expect("pkt"));
    let open_contour = kind_params(|p| matches!(p, OpParams::Contour { .. }), 1200.0, 300.0);
    h.execute(&world, CreateOperation::new(&world, "OpenContour", "Shared", SrcRef::Stock, open_contour).expect("cnt"));
    let cnt_e = model::find_by_name(&world, "OpenContour").expect("contour entity");
    open_feeds::set(&world, &cnt_e, OpenFeeds::BOTH);

    let err = ChangeTool::new(&world, "Shared", Tool { rpm: 12_000.0, feed: 900.0, ..before })
        .err()
        .expect("open Contour running feed rise must refuse the edit")
        .to_string();
    assert!(err.contains("OpenContour") && err.contains("has the stored feed 1200"), "unexpected error: {err}");
}
