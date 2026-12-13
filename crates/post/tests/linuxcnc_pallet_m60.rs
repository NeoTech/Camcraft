//! Pinning tests for #5556: LinuxCNC pallet change between setups (M60).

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
fn linuxcnc_writes_m60_between_setups_on_different_pallets() {
    let cps = repo_file("assets/posts/linuxcnc.cps");
    let machine = json!({
        "general": { "model": "HMC", "vendor": "Test", "kind": "mill", "pallet_changer": true }
    });
    let stream = "\
PARAM OperationName Op1
PARAM Pallet P1
PARAM SpindleSpeed 1000
TOOL 1 END MILL
SECTION
Rapid 0 0 10000
Feed 10000 0 -1000 F200000
ENDSECTION
PARAM OperationName Op2
PARAM Pallet P2
PARAM SpindleSpeed 1000
TOOL 1 END MILL
SECTION
Rapid 0 0 10000
Feed 10000 0 -1000 F200000
ENDSECTION
";
    let res = engine::run_with(&cps, &machine, stream, &json!({})).expect("pallet change post");
    assert!(
        res.program.lines().any(|l| l.trim() == "M60"),
        "expected M60 pallet change in program:\n{}",
        res.program
    );
    assert!(
        res.program.contains("(MSG, PALLET CHANGE: P2)"),
        "expected pallet change message in program:\n{}",
        res.program
    );
}

#[test]
fn linuxcnc_refuses_pallet_on_machine_without_pallet_changer() {
    let cps = repo_file("assets/posts/linuxcnc.cps");
    let machine: Value = json!({
        "general": { "model": "VMC", "vendor": "Test", "kind": "mill" }
    });
    let stream = "\
PARAM OperationName Op1
PARAM Pallet P1
PARAM SpindleSpeed 1000
TOOL 1 END MILL
SECTION
Rapid 0 0 10000
Feed 10000 0 -1000 F200000
ENDSECTION
";
    let res = engine::run_with(&cps, &machine, stream, &json!({})).expect("post returns warning");
    assert!(
        res.warnings.iter().any(|w| w.contains("pallet_changer")),
        "expected refusal naming pallet_changer, got: {:?}",
        res.warnings
    );
}
