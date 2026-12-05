//! Refusals before any plugin code runs: a stale approval, a forbidden import, a missing export, a core
//! module, an unknown entry.

use camcraft_plugin::{Grant, Package, PluginError};
use camcraft_plugin_wasm::{RunControl, run_importer};
use serde_json::json;

use crate::{GOOD_BODY, approved, component, manifest, mesh_file, run, with_body};

#[test]
fn a_stale_approval_is_refused_before_the_component_is_read() {
    let (package, grant) = approved(json!({}), with_body(GOOD_BODY));
    assert!(run(&package, &grant).is_ok());
    // One byte more in the component: the hash changes, and the bytes are not even a component.
    let mut changed = package.component_bytes().to_vec();
    changed.push(0);
    let changed = Package::new(manifest(json!({})), changed).expect("package");
    match run(&changed, &grant) {
        Err(PluginError::PermissionDenied(why)) => assert!(why.contains("approve it again"), "{why}"),
        other => panic!("{other:?}"),
    }
    // A changed manifest (a new deadline) is refused the same way.
    let changed = Package::new(manifest(json!({ "deadline_ms": 6_000 })), package.component_bytes().to_vec())
        .expect("package");
    assert!(matches!(run(&changed, &grant), Err(PluginError::PermissionDenied(_))));
}

#[test]
fn a_network_import_is_refused_by_name_before_it_runs() {
    // The body would trap; the refusal comes first.
    for name in ["wasi:sockets/tcp@0.2.0", "wasi:http/outgoing-handler@0.2.0", "example:net/fetch"] {
        let imports = format!("(import \"{name}\" (instance))");
        let (package, grant) = approved(json!({}), component(&imports, "", "unreachable"));
        match run(&package, &grant) {
            Err(PluginError::PermissionDenied(why)) => assert!(why.contains(name), "{why}"),
            other => panic!("{name}: {other:?}"),
        }
    }
}

#[test]
fn an_import_outside_the_wit_is_unsupported() {
    for name in [
        "wasi:filesystem/types@0.2.0",
        "camcraft:plugin/files@0.1.0",
        "camcraft:plugin/evaluate@0.1.0",
        "camcraft:plugin/log@0.2.0",
        "craft:plugin/design@0.2.0",
    ] {
        let imports = format!("(import \"{name}\" (instance))");
        let (package, grant) = approved(json!({}), component(&imports, "", "unreachable"));
        match run(&package, &grant) {
            Err(PluginError::Unsupported(why)) => assert!(why.contains(name), "{why}"),
            other => panic!("{name}: {other:?}"),
        }
    }
}

#[test]
fn a_core_module_or_garbage_is_not_a_component() {
    let core = wat::parse_str("(module (func (export \"import-file\")))").expect("core module");
    for bytes in [core, b"not wasm".to_vec()] {
        let package = Package::new(manifest(json!({})), bytes).expect("package");
        let grant = Grant::approve(&package);
        assert!(matches!(run(&package, &grant), Err(PluginError::InvalidInput(_))));
    }
}

#[test]
fn a_component_without_the_importer_export_is_refused() {
    let bytes = wat::parse_str("(component)").expect("empty component");
    let package = Package::new(manifest(json!({})), bytes).expect("package");
    let grant = Grant::approve(&package);
    match run(&package, &grant) {
        Err(PluginError::Unsupported(why)) => assert!(why.contains("camcraft:plugin/importer@0.1.0"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_unknown_entry_is_refused() {
    let (package, grant) = approved(json!({}), with_body(GOOD_BODY));
    let result = run_importer(&package, &grant, mesh_file(), "other", "{}", &RunControl::default());
    assert!(matches!(result, Err(PluginError::InvalidInput(_))), "{result:?}");
}

#[test]
fn the_install_check_refuses_what_a_run_refuses_and_runs_no_code() {
    use camcraft_plugin_wasm::check_component;
    // A good importer passes the check. A body that traps also passes: the check compiles, it never runs.
    let (package, _) = approved(json!({}), with_body(GOOD_BODY));
    assert_eq!(check_component(&package), Ok(()));
    let (package, grant) = approved(json!({}), with_body("unreachable"));
    assert_eq!(check_component(&package), Ok(()));
    assert!(matches!(run(&package, &grant), Err(PluginError::Trap(_))), "the same component traps when it runs");
    // A network import, an import outside the WIT, a core module and a missing export are refused.
    let (package, _) = approved(json!({}), component("(import \"wasi:sockets/tcp@0.2.0\" (instance))", "", "unreachable"));
    assert!(matches!(check_component(&package), Err(PluginError::PermissionDenied(_))));
    let (package, _) = approved(json!({}), component("(import \"wasi:filesystem/types@0.2.0\" (instance))", "", "unreachable"));
    assert!(matches!(check_component(&package), Err(PluginError::Unsupported(_))));
    let core = wat::parse_str("(module)").expect("core module");
    let package = Package::new(manifest(json!({})), core).expect("package");
    assert!(matches!(check_component(&package), Err(PluginError::InvalidInput(_))));
    let package = Package::new(manifest(json!({})), wat::parse_str("(component)").expect("component")).expect("package");
    assert!(matches!(check_component(&package), Err(PluginError::Unsupported(_))));
}
