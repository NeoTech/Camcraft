//! The quick tier's shipped-example rule (#3521): a change to a post script, a machine file, a shipped
//! example, or the post or toolpath engine runs the app suites that post or read the shipped examples.
//! Provenance: our own build law (AGENTS.md "Test the change, not everything"); the misses of PR #3478
//! (`example_catalog`) and PR #3464 (`first_part_programs`, red main #3572).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Inputs that change what a shipped example posts: post scripts, machine files, the post and
/// toolpath engines, the crates that both use, and the post gate of the app. Files under `examples/`
/// are matched separately by [`is_shipped_example_input`] so unreferenced scripts (e.g. model
/// generators) do not trigger the nine shipped-example suites (#9697).
const INPUTS: [&str; 8] = [
    "assets/posts/",
    "assets/machines/",
    "crates/post/src/",
    "crates/motion/src/",
    // #3557: the PR plan has no batch for the shared crates and does not run each app suite for the post gate.
    "crates/geometry/src/",
    "crates/cl/src/",
    "crates/app/src/posting",
    "crates/app/src/post_",
];

/// True when `path` (expected `/`-separated, compared ASCII case-insensitively like `quick.rs`)
/// is a shipped example artifact read or posted by [`SUITES`].
fn is_shipped_example_input(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("examples/") {
        if rest.starts_with("catalog/") {
            return true;
        }
        if let Some(model) = rest.strip_prefix("models/") {
            return model.ends_with(".obj");
        }
        return !rest.contains('/') && (rest.ends_with(".camproj") || rest.ends_with(".nc"));
    }
    INPUTS.iter().any(|p| lower.starts_with(p))
}

/// The `crates/app/tests` binaries that post a shipped example under `examples/`, compare a shipped `.nc`
/// byte for byte, or regenerate a catalog case. A binary that only reads an example as input
/// (`agie_native`) is not here; [`map_agie`] selects it.
pub const SUITES: [&str; 9] = [
    "example_catalog",
    "example_catalog_adaptive",
    "example_catalog_edge_work",
    "first_part_programs",
    "first_router_part",
    "first_4axis_part",
    "continuous_4axis_part",
    "tilt_basis_compat",
    "catalog_groove_part_off",
];

/// Selects app suites that read `examples/agie/` (#9697). The matching UI test module
/// (`egui_app::tests::agie_post`) is added by `ui_readers`.
fn map_agie(
    root: &Path,
    changed: &[String],
    whole: &mut BTreeSet<String>,
    why: &mut BTreeMap<String, String>,
) {
    let add = |bin: &str, hit: &str, whole: &mut BTreeSet<String>, why: &mut BTreeMap<String, String>| {
        if crate::suites::entry(root, "app", bin).is_file() {
            let key = format!("app:{bin}");
            why.entry(key.clone()).or_insert_with(|| format!("{hit} is read by {bin} (#9697)"));
            whole.insert(key);
        }
    };
    if let Some(hit) = changed.iter().find(|f| f.to_ascii_lowercase().starts_with("examples/agie/")) {
        add("agie_native", hit, whole, why);
    }
    if let Some(hit) = changed.iter().find(|f| {
        matches!(
            f.to_ascii_lowercase().as_str(),
            "examples/agie/punch.camscript" | "examples/agie/punch.obj"
        )
    }) {
        add("stock_one_piece", hit, whole, why);
    }
    if let Some(hit) = changed
        .iter()
        .find(|f| f.eq_ignore_ascii_case("examples/agie/reentrant-die.dxf"))
    {
        add("wire_dxf_selection", hit, whole, why);
    }
}

/// Adds the shipped-example suites (each one that exists) as whole app suites when the diff touches one
/// of [`INPUTS`] or a shipped example read by [`SUITES`], plus `examples/agie/` readers via [`map_agie`].
/// A listed suite that does not exist gets a line in the plan. The catalog rule (#2393) runs first, so
/// `examples/catalog/` keeps its own reason.
pub fn map(root: &Path, changed: &[String], whole: &mut BTreeSet<String>, why: &mut BTreeMap<String, String>, notes: &mut Vec<String>) {
    crate::catalog::map_catalog(root, changed, whole, why);
    map_agie(root, changed, whole, why);
    let Some(hit) = changed.iter().find(|f| is_shipped_example_input(f)) else {
        return;
    };
    for bin in SUITES {
        if !root.join(format!("crates/app/tests/{bin}.rs")).is_file() {
            notes.push(format!("  app:{bin}: NO SUITE of this name - example_suites::SUITES lists it (#3521)"));
            continue;
        }
        let key = format!("app:{bin}");
        why.entry(key.clone()).or_insert_with(|| format!("{hit} can change a shipped example (#3521)"));
        whole.insert(key);
    }
}
