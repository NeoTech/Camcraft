//! The loss report that an importer returns: what it did not carry over, in the shape of SolidCraft's
//! published loss report (summary, items with severity, title, subject, message and code, and details).

use camcraft_plugin::{Limit, LossReport, LossSeverity, MAX_JSON_BYTES, MAX_LOSS_ITEMS, PluginError};
use serde_json::json;

#[test]
fn a_loss_report_parses() {
    let text = json!({
        "summary": "1 thing was not carried over",
        "items": [{ "severity": "dropped", "title": "Colours", "subject": "face 3", "message": "the colour is gone", "code": "c1" }],
        "details": { "faces": 12 }
    })
    .to_string();
    let report = LossReport::parse(&text).expect("valid");
    assert_eq!(report.summary, "1 thing was not carried over");
    assert_eq!(report.items.len(), 1);
    assert_eq!(report.items[0].severity, LossSeverity::Dropped);
    assert_eq!(report.items[0].message, "the colour is gone");
    assert_eq!(report.details, json!({ "faces": 12 }));
    let empty = LossReport::parse("{}").expect("all fields are optional");
    assert_eq!(empty, LossReport::default());
}

#[test]
fn a_wrong_loss_report_is_invalid_input() {
    for bad in [
        "not json",
        "[]",
        r#"{"summary": 1}"#,
        r#"{"other": 1}"#,
        r#"{"items": [{"severity": "lost", "message": "x"}]}"#,
        r#"{"items": [{"severity": "info"}]}"#,
        r#"{"items": [{"severity": "info", "message": "two\nlines"}]}"#,
        r#"{"items": [{"severity": "info", "message": ""}]}"#,
    ] {
        assert!(matches!(LossReport::parse(bad), Err(PluginError::InvalidInput(_))), "{bad}");
    }
    let long = json!({ "summary": "s".repeat(241) }).to_string();
    assert!(matches!(LossReport::parse(&long), Err(PluginError::InvalidInput(_))));
}

#[test]
fn the_loss_report_has_size_limits() {
    let item = json!({ "severity": "info", "message": "m" });
    let many = json!({ "items": vec![item; MAX_LOSS_ITEMS + 1] }).to_string();
    assert_eq!(LossReport::parse(&many), Err(PluginError::LimitExceeded { limit: Limit::LossItems, allowed: 4096 }));
    let big = json!({ "details": "d".repeat(MAX_JSON_BYTES as usize) }).to_string();
    assert_eq!(LossReport::parse(&big), Err(PluginError::LimitExceeded { limit: Limit::JsonSize, allowed: MAX_JSON_BYTES }));
}
