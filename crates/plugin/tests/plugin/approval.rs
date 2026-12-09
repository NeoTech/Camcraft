//! The approval hash covers each byte of the manifest and the component; a grant may only narrow.

use camcraft_plugin::{
    Grant, Limit, LimitGrant, Limits, MAX_COMPONENT_BYTES, Package, PluginError, approval_hash,
};
use serde_json::json;

use crate::{good, with};

fn package(manifest: &serde_json::Value, component: &[u8]) -> Package {
    Package::new(manifest.to_string().into_bytes(), component.to_vec()).expect("package")
}

#[test]
fn the_hash_is_64_lowercase_hex_digits_and_stable() {
    let a = approval_hash(b"{}", b"\0asm");
    assert_eq!(a.len(), 64);
    assert!(a.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)), "{a}");
    assert_eq!(a, approval_hash(b"{}", b"\0asm"));
}

#[test]
fn one_changed_byte_changes_the_hash() {
    let manifest = good().to_string().into_bytes();
    let component = b"\0asm\x0d\0\x01\0component bytes".to_vec();
    let base = approval_hash(&manifest, &component);
    for i in [0, manifest.len() / 2, manifest.len() - 1] {
        let mut changed = manifest.clone();
        changed[i] ^= 1;
        assert_ne!(approval_hash(&changed, &component), base, "manifest byte {i}");
    }
    for i in [0, component.len() - 1] {
        let mut changed = component.clone();
        changed[i] ^= 1;
        assert_ne!(approval_hash(&manifest, &changed), base, "component byte {i}");
    }
}

#[test]
fn the_framing_is_tag_manifest_length_manifest_component() {
    // SHA-256 of `camcraft-plugin-approval-v1\0`, the manifest length as 8 bytes little-endian, the
    // manifest bytes and the component bytes. The values were made with Python's hashlib, not with this crate.
    assert_eq!(approval_hash(b"{}", b"\0asm"), "b51207335bb3e82fa61fff426e5fff712f4018dd63ef860b4aa5f40bed9686f5");
    assert_eq!(approval_hash(b"", b""), "a7a0e95b379a7f295ea6e92e6137250b776598e4e071b45ce52d007d54055d75");
}

#[test]
fn the_framing_separates_manifest_and_component() {
    // The same bytes, split at another place, must not give the same hash.
    assert_ne!(approval_hash(b"ab", b"c"), approval_hash(b"a", b"bc"));
    assert_ne!(approval_hash(b"", b"abc"), approval_hash(b"abc", b""));
}

#[test]
fn a_grant_allows_only_the_exact_hash() {
    let p = package(&good(), b"component");
    let grant = Grant::approve(&p);
    assert!(grant.allows(p.hash()));
    let effective = grant.effective(&p).expect("approved");
    assert_eq!(effective.limits, Limits::DEFAULT);
    assert!(!effective.input_folder, "an approval gives no input folder unless it says so");

    let changed_component = package(&good(), b"component!");
    assert!(!grant.allows(changed_component.hash()));
    assert!(matches!(grant.effective(&changed_component), Err(PluginError::PermissionDenied(_))));

    let changed_manifest = package(&with("/version", Some(json!("1.2.4"))), b"component");
    assert!(!grant.allows(changed_manifest.hash()));
    assert!(matches!(grant.effective(&changed_manifest), Err(PluginError::PermissionDenied(_))));

    let other_id = package(&with("/id", Some(json!("other"))), b"component");
    let mut moved = Grant::approve(&p);
    moved.approved_hash = other_id.hash().to_string();
    assert!(matches!(moved.effective(&other_id), Err(PluginError::PermissionDenied(_))));
}

#[test]
fn a_grant_may_only_narrow_the_manifest() {
    let manifest = with("/runtime/limits", Some(json!({ "deadline_ms": 60_000, "fuel": 1_000_000_000 })));
    let p = package(&manifest, b"component");
    let mut grant = Grant::approve(&p);
    grant.limits = LimitGrant { deadline_ms: Some(10_000), memory_mib: Some(32), ..LimitGrant::default() };
    grant.input_folder = true;
    let effective = grant.effective(&p).expect("narrower");
    assert_eq!(
        effective.limits,
        Limits { fuel: 1_000_000_000, memory_mib: 32, deadline_ms: 10_000, host_calls: 256, stack_kib: 512 }
    );
    assert!(effective.input_folder);

    grant.limits = LimitGrant { deadline_ms: Some(60_001), ..LimitGrant::default() };
    assert_eq!(
        grant.effective(&p),
        Err(PluginError::OverCeiling { limit: Limit::Deadline, requested: 60_001, allowed: 60_000 })
    );
    grant.limits = LimitGrant { fuel: Some(0), ..LimitGrant::default() };
    assert!(matches!(grant.effective(&p), Err(PluginError::PermissionDenied(_))));
}

#[test]
fn an_input_folder_needs_the_manifest_to_ask() {
    let p = package(&with("/runtime/permissions", None), b"component");
    let mut grant = Grant::approve(&p);
    grant.input_folder = true;
    assert!(matches!(grant.effective(&p), Err(PluginError::PermissionDenied(_))));
}

#[test]
fn the_grant_record_round_trips_and_refuses_unknown_fields() {
    let p = package(&good(), b"component");
    let mut grant = Grant::approve(&p);
    grant.limits.deadline_ms = Some(1_000);
    let text = serde_json::to_string(&grant).expect("serialize");
    let back: Grant = serde_json::from_str(&text).expect("deserialize");
    assert_eq!(back, grant);
    let mut value: serde_json::Value = serde_json::from_str(&text).expect("json");
    value["net"] = json!(true);
    assert!(serde_json::from_value::<Grant>(value).is_err());
    let minimal = json!({ "plugin_id": "off-mesh", "approved_hash": p.hash() });
    let minimal: Grant = serde_json::from_value(minimal).expect("defaults");
    assert_eq!(minimal, Grant::approve(&p));
}

#[test]
fn a_component_over_64_mib_is_refused() {
    let big = vec![0u8; MAX_COMPONENT_BYTES as usize + 1];
    let result = Package::new(good().to_string().into_bytes(), big);
    assert_eq!(
        result.map(|_| ()),
        Err(PluginError::LimitExceeded { limit: Limit::ComponentSize, allowed: MAX_COMPONENT_BYTES })
    );
}
