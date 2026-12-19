//! #7284: the `nest_sheet` MCP tool over the geometry nesting solver. A multi-part job
//! lays out with correct counts and utilization, the same each call; an oversized part
//! comes back unplaced with the solver's reason; malformed jobs are refused by name.
//! Part of the `mcp` suite (AGENTS.md "New tests join a directory suite"); its Gate map
//! names app::mcp::nest_tools. Provenance: our own tests over the solver's public API.

use super::Client;

use serde_json::{Value, json};

fn rect(w: f64, h: f64) -> Value {
    json!([[0, 0], [w, 0], [w, h], [0, h]])
}

#[test]
fn nest_sheet_lays_out_quantities_deterministically() {
    let mut c = Client::new();
    let args = json!({
        "sheet": {"width": 100, "height": 100, "part_gap": 5},
        "parts": [
            {"id": "plate", "quantity": 4, "outer": rect(40.0, 30.0)},
            {"id": "small", "quantity": 2, "outer": rect(30.0, 30.0)},
        ],
    });
    let out = c.ok("nest_sheet", args.clone());
    assert_eq!(out["total_requested"], 6);
    assert_eq!(out["total_placed"], 6);
    assert_eq!(out["placed_counts"]["plate"], 4);
    assert_eq!(out["placed_counts"]["small"], 2);
    assert!(
        out["unplaced"].as_array().is_some_and(|u| u.is_empty()),
        "nothing unplaced: {out}"
    );
    let placed: usize = out["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["placements"].as_array().unwrap().len())
        .sum();
    assert_eq!(placed, 6);
    assert!(out["overall_utilization_pct"].as_f64().unwrap() > 0.0);
    // The same job lays out the same way twice.
    assert_eq!(c.ok("nest_sheet", args), out);
}

#[test]
fn nest_sheet_spacing_can_force_a_second_sheet() {
    let mut c = Client::new();
    // Each 50 mm square inflates by cut_width (0) + part_gap/2 (5) on the outside cuts:
    // 60 mm effective, so two cannot share a 100 mm sheet.
    let out = c.ok(
        "nest_sheet",
        json!({
            "sheet": {"width": 100, "height": 100, "part_gap": 10},
            "parts": [{"id": "half", "quantity": 2, "outer": rect(50.0, 50.0)}],
        }),
    );
    assert_eq!(out["sheet_count"], 2);
    assert_eq!(out["total_placed"], 2);
}

#[test]
fn nest_sheet_reports_oversize_as_unplaced() {
    let mut c = Client::new();
    let out = c.ok(
        "nest_sheet",
        json!({
            "sheet": {"width": 100, "height": 100},
            "parts": [{"id": "toobig", "outer": rect(200.0, 10.0)}],
        }),
    );
    assert_eq!(out["total_placed"], 0);
    let unplaced = out["unplaced"].as_array().unwrap();
    assert_eq!(unplaced.len(), 1);
    assert_eq!(unplaced[0]["part_id"], "toobig");
    assert!(
        unplaced[0]["reason"]
            .as_str()
            .is_some_and(|r| !r.is_empty()),
        "a reason is named"
    );
}

#[test]
fn nest_sheet_refuses_bad_jobs_by_name() {
    let mut c = Client::new();
    let sheet = json!({"width": 100, "height": 100});
    assert!(
        c.refused("nest_sheet", json!({"sheet": sheet, "parts": []}))
            .contains("parts")
    );
    let dup = c.refused(
        "nest_sheet",
        json!({"sheet": sheet.clone(), "parts": [
            {"id": "a", "outer": rect(10.0, 10.0)},
            {"id": "a", "outer": rect(10.0, 10.0)},
        ]}),
    );
    assert!(dup.contains("duplicate"), "{dup}");
    let zero = c.refused(
        "nest_sheet",
        json!({"sheet": sheet.clone(), "parts": [{"id": "a", "quantity": 0, "outer": rect(10.0, 10.0)}]}),
    );
    assert!(zero.contains("quantity"), "{zero}");
    let no_outer = c.refused(
        "nest_sheet",
        json!({"sheet": sheet, "parts": [{"id": "a"}]}),
    );
    assert!(no_outer.contains("outer"), "{no_outer}");
}
