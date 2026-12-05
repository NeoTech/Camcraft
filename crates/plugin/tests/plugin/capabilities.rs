//! Capabilities are `name@major.minor` (a patch number may follow, and it changes nothing). While the major version is 0, the minor must match exactly.

use camcraft_plugin::{Capability, PluginError};
use serde_json::json;

use crate::{parse, refused_field, with};

fn cap(text: &str) -> Capability {
    Capability::parse(text).expect("capability")
}

#[test]
fn the_version_rule() {
    // Major 0: the minor must be equal.
    assert!(cap("formats@0.1").serves(&cap("formats@0.1")));
    assert!(!cap("formats@0.2").serves(&cap("formats@0.1")));
    assert!(!cap("formats@0.1").serves(&cap("formats@0.2")));
    assert!(!cap("formats@0.1").serves(&cap("formats@0.0")));
    // From major 1: an older minor of the same major is served, a newer one is not.
    assert!(cap("formats@1.3").serves(&cap("formats@1.0")));
    assert!(cap("formats@1.3").serves(&cap("formats@1.3")));
    assert!(!cap("formats@1.3").serves(&cap("formats@1.4")));
    assert!(!cap("formats@2.0").serves(&cap("formats@1.0")));
    assert!(!cap("commands@0.1").serves(&cap("formats@0.1")));
}

#[test]
fn capability_syntax() {
    for bad in ["formats", "formats@0", "formats@0.1.0.1", "formats@0.1.x", "Formats@0.1", "formats@01.1", "@0.1", "formats@0.x"] {
        assert_eq!(Capability::parse(bad), None, "{bad:?}");
        assert_eq!(refused_field(parse(&with("/capabilities", Some(json!([bad]))))), "capabilities[0]", "{bad:?}");
    }
}

#[test]
fn a_capability_that_the_host_does_not_have_is_unsupported() {
    let newer = parse(&with("/capabilities", Some(json!(["formats@0.2"]))));
    match newer {
        Err(PluginError::Unsupported(why)) => {
            assert!(why.contains("formats 0.2") && why.contains("formats 0.1"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    let older = parse(&with("/capabilities", Some(json!(["formats@0.0"]))));
    assert!(matches!(older, Err(PluginError::Unsupported(_))), "{older:?}");
    let unknown = parse(&with("/capabilities", Some(json!(["formats@0.1", "commands@0.1"]))));
    match unknown {
        Err(PluginError::Unsupported(why)) => assert!(why.contains("commands@0.1"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_importer_must_list_the_formats_capability_once() {
    assert_eq!(refused_field(parse(&with("/capabilities", Some(json!([]))))), "capabilities");
    let twice = parse(&with("/capabilities", Some(json!(["formats@0.1", "formats@0.1"]))));
    assert_eq!(refused_field(twice), "capabilities[1]");
}
