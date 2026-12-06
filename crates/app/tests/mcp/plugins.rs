//! The MCP plugin tools over the tool handlers: install (and its dry run), approve, list, remove, and
//! `import_with_plugin`, which adds the model as one undo step through the built-in import door. Each
//! refusal changes nothing: an unapproved or changed plugin, bytes in an undeclared format, a mesh that
//! the import gate refuses.
//! Provenance: CamCraft's plugin design (docs/decisions/4831-plugins-3-app.md); all fixtures are invented here.

use std::path::Path;

use camcraft_plugin::approval_hash;
use serde_json::{Value, json};

use super::Client;
use super::plugin_fixture::{ID, box_stl, manifest, mesh_file, package, writes, writes_with};

fn client(dir: &Path) -> Client {
    let mut c = Client::new();
    c.server.set_user_plugins_dir(dir.join("plugins"));
    c
}

fn models(c: &mut Client) -> Vec<String> {
    let job = c.ok("get_job", json!({}));
    job["models"].as_array().map(|m| m.iter().filter_map(|r| r["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

/// Installs the package of `component` (declaring `formats`) and approves it; gives its hash.
fn approved(c: &mut Client, dir: &Path, formats: &[&str], component: &[u8]) -> String {
    let pkg = package(&dir.join("src"), &manifest(formats), component);
    let out = c.ok("install_plugin", json!({ "path": pkg }));
    let hash = out["hash"].as_str().expect("hash").to_owned();
    c.ok("approve_plugin", json!({ "plugin": ID, "hash": hash }));
    hash
}

fn import(c: &mut Client, dir: &Path) -> (bool, Value) {
    c.call("import_with_plugin", json!({ "plugin": ID, "entry": "mesh", "path": mesh_file(dir), "options": { "scale": 1 } }))
}

#[test]
fn an_approved_importer_adds_a_model_as_one_undo_step() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client(dir.path());
    let pkg = package(&dir.path().join("src"), &manifest(&["stl"]), &writes(&box_stl(dir.path())));
    let review = c.ok("install_plugin", json!({ "path": pkg, "dry_run": true }));
    assert_eq!(review["installed"], json!(false), "{review}");
    assert!(!dir.path().join("plugins").join(ID).exists(), "a dry run writes nothing");
    let installed = c.ok("install_plugin", json!({ "path": pkg }));
    assert_eq!((installed["installed"].clone(), installed["hash"].clone()), (json!(true), review["hash"].clone()));
    assert_eq!(installed["not_copied"], json!(["README.md"]), "{installed}");
    let row = &c.ok("list_plugins", json!({}))["plugins"][0];
    assert_eq!((row["id"].clone(), row["approved"].clone(), row["hash"].clone()), (json!(ID), json!(false), json!("not approved")));
    c.ok("approve_plugin", json!({ "plugin": ID, "hash": review["hash"] }));
    let row = &c.ok("list_plugins", json!({}))["plugins"][0];
    assert_eq!((row["approved"].clone(), row["hash"].clone()), (json!(true), json!("ok")), "{row}");

    let (refused, out) = import(&mut c, dir.path());
    assert!(!refused, "{out}");
    assert_eq!((out["model"].clone(), out["facets"].clone(), out["format"].clone()), (json!("part"), json!(12), json!("stl")));
    assert_eq!(out["loss_report"]["summary"], json!("face colours were dropped"), "{out}");
    assert_eq!(out["loss_report"]["items"][0]["severity"], json!("dropped"), "{out}");
    assert_eq!(models(&mut c), ["part"]);
    c.ok("undo", json!({}));
    assert!(models(&mut c).is_empty(), "one undo removes the imported model");
    c.ok("redo", json!({}));
    assert_eq!(models(&mut c), ["part"], "redo adds it again");
    let why = c.refused("import_with_plugin", json!({ "plugin": ID, "entry": "mesh", "path": mesh_file(dir.path()) }));
    assert!(why.contains("already"), "a second import with the same name changes nothing: {why}");
}

#[test]
fn an_unapproved_plugin_is_refused() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client(dir.path());
    let pkg = package(&dir.path().join("src"), &manifest(&["stl"]), &writes(&box_stl(dir.path())));
    c.ok("install_plugin", json!({ "path": pkg }));
    let (refused, why) = import(&mut c, dir.path());
    assert!(refused && why.as_str().is_some_and(|w| w.contains("is not approved")), "{why}");
    assert!(models(&mut c).is_empty());
    let why = c.refused("approve_plugin", json!({ "plugin": ID, "hash": "00".repeat(32) }));
    assert!(why.contains("is not the hash of the installed plugin"), "another hash is refused: {why}");
}

#[test]
fn one_changed_byte_makes_the_approval_stale() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client(dir.path());
    approved(&mut c, dir.path(), &["stl"], &writes(&box_stl(dir.path())));
    let wasm = dir.path().join("plugins").join(ID).join("test_mesh.wasm");
    let mut bytes = std::fs::read(&wasm).expect("installed component");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(&wasm, bytes).expect("tamper");
    let row = &c.ok("list_plugins", json!({}))["plugins"][0];
    assert_eq!((row["approved"].clone(), row["hash"].clone()), (json!(false), json!("stale")), "{row}");
    let (refused, why) = import(&mut c, dir.path());
    assert!(refused && why.as_str().is_some_and(|w| w.contains("changed after it was approved")), "{why}");
    assert!(models(&mut c).is_empty());
}

#[test]
fn bytes_in_a_format_that_the_entry_does_not_declare_are_refused() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client(dir.path());
    approved(&mut c, dir.path(), &["stl"], &writes(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n"));
    let (refused, why) = import(&mut c, dir.path());
    let why = why.as_str().unwrap_or_default().to_owned();
    assert!(refused && why.contains("wrote obj bytes") && why.contains("declares only stl"), "{why}");
    assert!(models(&mut c).is_empty());
}

#[test]
fn a_mesh_that_the_built_in_import_refuses_is_refused() {
    // A NaN vertex, and a binary STL head that declares more facets than MAX_FACETS.
    let nan = b"solid t\n facet normal 0 0 1\n  outer loop\n   vertex nan 0 0\n   vertex 1 0 0\n   vertex 0 1 0\n  endloop\n endfacet\nendsolid t\n".to_vec();
    let mut huge = vec![0u8; 80];
    let over = u32::try_from(camcraft_app::geometry::import::MAX_FACETS + 1).expect("fits u32");
    huge.extend_from_slice(&over.to_le_bytes());
    for (model, word) in [(nan, "non-finite"), (huge, "import limit")] {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut c = client(dir.path());
        approved(&mut c, dir.path(), &["stl"], &writes(&model));
        let (refused, why) = import(&mut c, dir.path());
        let why = why.as_str().unwrap_or_default().to_owned();
        assert!(refused && why.contains("is refused") && why.contains(word), "{word}: {why}");
        assert!(models(&mut c).is_empty(), "{word}");
    }
}

#[test]
fn a_dry_run_gives_the_hash_and_runs_no_code() {
    // The core module's start function traps: a run of it fails, a review never starts it.
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client(dir.path());
    let trapping = writes_with(&box_stl(dir.path()), "(func $boom unreachable) (start $boom)");
    let pkg = package(&dir.path().join("src"), &manifest(&["stl"]), &trapping);
    let review = c.ok("install_plugin", json!({ "path": pkg, "dry_run": true }));
    let want = approval_hash(manifest(&["stl"]).to_string().as_bytes(), &trapping);
    assert_eq!(review["hash"], json!(want));
    assert_eq!(review["entries"][0]["formats"], json!(["stl"]), "{review}");
    assert_eq!(review["permissions"], json!({ "network": false, "input_folder": false }), "{review}");
    assert_eq!(review["limits"]["fuel"], json!(10_000_000), "{review}");
    assert!(!dir.path().join("plugins").exists(), "a dry run writes nothing");
    c.ok("install_plugin", json!({ "path": pkg }));
    c.ok("approve_plugin", json!({ "plugin": ID, "hash": want }));
    let (refused, why) = import(&mut c, dir.path());
    assert!(refused && why.as_str().is_some_and(|w| w.contains("stopped with an error")), "the code traps when it runs: {why}");
}

#[test]
fn an_approval_only_narrows_the_manifest() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client(dir.path());
    let pkg = package(&dir.path().join("src"), &manifest(&["stl"]), &writes(&box_stl(dir.path())));
    let hash = c.ok("install_plugin", json!({ "path": pkg }))["hash"].clone();
    let why = c.refused("approve_plugin", json!({ "plugin": ID, "hash": hash, "limits": { "fuel": 20_000_000 } }));
    assert!(why.contains("fuel 20000000 is more than the allowed 10000000"), "{why}");
    let why = c.refused("approve_plugin", json!({ "plugin": ID, "hash": hash, "input_folder": true }));
    assert!(why.contains("does not ask for the input folder"), "{why}");
    let ok = c.ok("approve_plugin", json!({ "plugin": ID, "hash": hash, "limits": { "fuel": 5_000_000 } }));
    assert_eq!(ok["limits"]["fuel"], json!(5_000_000), "{ok}");
    assert!(c.ok("list_plugins", json!({}))["plugins"][0]["approved"] == json!(true));
}

#[test]
fn remove_deletes_the_package_and_its_approval() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client(dir.path());
    approved(&mut c, dir.path(), &["stl"], &writes(&box_stl(dir.path())));
    let plugins = dir.path().join("plugins");
    assert!(plugins.join(".grants").join(format!("{ID}.json")).is_file());
    let out = c.ok("remove_plugin", json!({ "plugin": ID }));
    assert_eq!((out["package_removed"].clone(), out["approval_removed"].clone()), (json!(true), json!(true)));
    assert!(!plugins.join(ID).exists() && !plugins.join(".grants").join(format!("{ID}.json")).exists());
    assert_eq!(c.ok("list_plugins", json!({}))["plugins"], json!([]));
    assert!(c.refused("remove_plugin", json!({ "plugin": ID })).contains("no plugin"));
    let why = c.refused("remove_plugin", json!({ "plugin": "../plugins" }));
    assert!(why.contains("is not a plugin id"), "an id never names a path: {why}");
}

#[test]
fn a_component_with_a_network_import_is_refused_at_install() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client(dir.path());
    let text = include_str!("../../../plugin-wasm/tests/runtime/importer.wat")
        .replacen(";; @IMPORTS@", "(import \"wasi:sockets/tcp@0.2.0\" (instance))", 1)
        .replacen(";; @MODULE@", "", 1)
        .replacen(";; @BODY@", "unreachable", 1);
    let net = wat::parse_str(text).expect("component");
    let pkg = package(&dir.path().join("src"), &manifest(&["stl"]), &net);
    for tool in ["check_plugin", "install_plugin"] {
        let why = c.refused(tool, json!({ "path": pkg }));
        assert!(why.contains("network"), "{tool}: {why}");
    }
    assert!(!dir.path().join("plugins").join(ID).exists());
}

#[test]
fn the_live_gate_asks_before_a_plugin_install_approval_import_or_removal() {
    use camcraft_app::mcp::{GateKind, requires_approval};
    for tool in ["install_plugin", "approve_plugin", "import_with_plugin"] {
        assert_eq!(requires_approval(tool, &json!({})), Some(GateKind::FilePathAccess), "{tool}");
    }
    assert_eq!(requires_approval("remove_plugin", &json!({})), Some(GateKind::FileWrite));
    assert_eq!(requires_approval("list_plugins", &json!({})), None);
}
