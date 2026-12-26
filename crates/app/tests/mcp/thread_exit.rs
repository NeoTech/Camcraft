//! #9142: a through thread reaches the exit of its hole at the default
//! break-through for each start count, and a stated break-through that is
//! shorter than the climb of the lead-in arc is named on the operation.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{Client, tmp_dir};

/// The plate's top; its through holes leave it at Z0.
const TOP: f64 = 5.0;
const PITCH: f64 = 1.25;

/// The lowest Z word of a G02 or G03 block of `nc`: where the lead-in arc
/// ends and the helix starts.
fn helix_start(nc: &str) -> f64 {
    nc.lines()
        .filter(|l| l.contains("G02") || l.contains("G03") || l.contains("G2 ") || l.contains("G3 "))
        .filter_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix('Z')))
        .filter_map(|z| z.parse::<f64>().ok())
        .fold(f64::INFINITY, f64::min)
}

/// The plain 6.8 mm through hole, drilled, then the 1.25 mm pitch mill.
fn plate() -> Client {
    let plate = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/thread_plate.step");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": plate.display().to_string(), "name": "part" }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    for (kind, tool, name) in [("Drill", "DR-0680", "Open"), ("Thread", "TM-0600-P125", "Mill")] {
        c.ok("add_tool", json!({ "catalog": tool }));
        c.ok("add_operation", json!({ "kind": kind, "tool": tool, "source": "part", "name": name }));
        c.ok("add_picked_hole", json!({ "name": name, "at": [45.4, 12.0, 2.5] }));
    }
    c.ok("generate", json!({ "name": "Open" }));
    c
}

/// Generates and posts the thread: the reply of `generate`, and the height
/// at which the posted helix starts.
fn ride(c: &mut Client, nc: &PathBuf, starts: u8, run: Option<f64>) -> (Value, f64) {
    // A lead of many starts runs out high above the hole.
    let mut params = json!({ "clearance_z": TOP + 60.0 });
    // Only what is not the default: one start is the absent key.
    if starts > 1 {
        params["thread_starts"] = json!(starts);
    }
    if let Some(run) = run {
        params["break_through"] = json!(run);
    }
    c.ok("edit_operation", json!({ "name": "Mill", "params": params }));
    let made = c.ok("generate", json!({ "name": "Mill" }));
    assert_eq!(c.ok("verify", json!({}))["ok"], json!(true), "{starts} starts, {run:?}");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let low = helix_start(&std::fs::read_to_string(nc).expect("posted"));
    std::fs::remove_file(nc).expect("removed");
    (made, low)
}

#[test]
fn a_through_thread_is_cut_to_its_exit_for_each_start_count() {
    let nc = tmp_dir("thread_exit").join("thread.nc");
    let mut c = plate();
    for starts in [1_u8, 4, 5, 8] {
        let (made, low) = ride(&mut c, &nc, starts, None);
        // One pitch past the exit up to 4 starts, a quarter of the lead after.
        let lead = f64::from(starts) * PITCH;
        let want = lead * 0.25 - PITCH.max(lead * 0.25);
        assert!((low - want).abs() < 0.0015, "{starts} starts: the helix starts at Z{low}, not Z{want}");
        assert!(!made.to_string().contains("has no thread"), "{made}");
    }
}

#[test]
fn a_stated_break_through_under_the_climb_is_named() {
    let nc = tmp_dir("thread_exit_short").join("thread.nc");
    let mut c = plate();
    // 8 starts: a 10 mm lead, so the lead-in arc climbs 2.5 mm.
    let (made, low) = ride(&mut c, &nc, 8, Some(1.25));
    assert!((low - 1.25).abs() < 0.0015, "the stated break-through is kept: Z{low}");
    let made = made.to_string();
    assert!(made.contains("last 1.250 mm") && made.contains("has no thread") && made.contains("at least 2.500 mm"), "{made}");
    // The note of #9122 on the same thread stays beside it: 3.75 mm of a 10 mm lead.
    assert!(made.contains("has 0.37 of one turn"), "{made}");
    // Enough: not named.
    let (made, low) = ride(&mut c, &nc, 8, Some(2.5));
    assert!(low.abs() < 0.0015, "Z{low}");
    assert!(!made.to_string().contains("has no thread"), "{made}");
}
