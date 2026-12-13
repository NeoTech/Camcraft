//! Pinning tests for #3596 and #3597 (bundle #4672):
//! - #3596: EXAMPLE condition row emits a non-blocking warning in PostOutput::warnings.
//! - #3597: sodick-alc400g.mch marks example_guides and example_awt, and wire-iso.cps
//!          emits warning lines when posting with those marked example values.

use std::path::PathBuf;

use camcraft_post::post::engine;
use serde_json::{Value, json};

fn repo_file(rel: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    std::fs::read_to_string(root.join(rel)).expect(rel)
}

#[test]
fn example_condition_row_emits_non_blocking_warning_in_post_result() {
    let machine: Value = serde_json::from_str(&repo_file("assets/machines/sodick-alc400g.mch")).unwrap();
    let cps = repo_file("assets/posts/sodick-wire.cps");
    let stream = "PARAM OperationName Wire1\nPARAM EdmCondition C110\nPARAM WireSide punch\nSECTION\nRapid -30000 0 0\nFeed -20000 0 0 F2000\nENDSECTION\n";

    let res = engine::run_with(&cps, &machine, stream, &json!({})).expect("post should not block");
    assert!(
        res.warnings.iter().any(|w| w.contains("EXAMPLE condition C110")),
        "expected non-blocking EXAMPLE condition warning, got: {:?}",
        res.warnings
    );
}

#[test]
fn sodick_starter_marks_example_guides_and_awt_and_wire_iso_warns_on_taper() {
    let mut machine: Value = serde_json::from_str(&repo_file("assets/machines/sodick-alc400g.mch")).unwrap();
    assert_eq!(machine["edm"]["example_guides"], json!(true));
    assert_eq!(machine["edm"]["example_awt"], json!(true));

    let fixture: Value = serde_json::from_str(&repo_file("crates/app/tests/edm/wire-iso-fixture.mch")).unwrap();
    machine["edm"]["codes"] = fixture["edm"]["codes"].clone();

    let cps = repo_file("assets/posts/wire-iso.cps");
    let stream = "PARAM OperationName Taper1\nPARAM EdmCondition C110\nPARAM WireSide punch\nPARAM WireTaper 3.0\nSECTION\nRapid -30000 0 0\nFeed -20000 0 0 F2000\nENDSECTION\n";

    let res = engine::run_with(&cps, &machine, stream, &json!({})).expect("wire-iso taper post");
    assert!(
        res.program.contains("WARNING MACHINE edm.awt IS AN EXAMPLE VALUE"),
        "expected example_awt warning in program:\n{}",
        res.program
    );
    assert!(
        res.program.contains("WARNING MACHINE edm.lower_guide_z AND edm.upper_guide_z ARE EXAMPLE VALUES"),
        "expected example_guides warning in program:\n{}",
        res.program
    );
}
