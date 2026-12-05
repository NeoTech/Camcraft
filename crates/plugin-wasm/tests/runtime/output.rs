//! The checks of what a plugin gives: the model chunks and the model size, a model at all, and the loss
//! report. A model over a limit fails the run also when the plugin goes on and returns a result.

use camcraft_plugin::{Limit, MAX_CHUNK_BYTES, MAX_JSON_BYTES, MAX_LOSS_ITEMS, MAX_MODEL_BYTES, PluginError};
use serde_json::json;

use crate::{WRITE_MODEL, approved, component, data, ok_data, run, with_body, words};

/// Grows the memory to 2.25 MiB, so that 1 MiB and more from 1 MiB on can be written.
const GROW: &str = "(drop (memory.grow (i32.const 32)))";

#[test]
fn a_model_chunk_over_1_mib_fails_the_run() {
    // The plugin does not look at the refusal and returns its result: the run fails all the same.
    let body = format!("{GROW} (call $write (i32.const 1048576) (i32.const 1048577) (i32.const 600)) (i32.const 1024)");
    let (package, grant) = approved(json!({}), with_body(&body));
    assert_eq!(
        run(&package, &grant).map(|_| ()),
        Err(PluginError::LimitExceeded { limit: Limit::ChunkSize, allowed: MAX_CHUNK_BYTES })
    );
}

#[test]
fn a_model_over_256_mib_fails_the_run() {
    // 257 chunks of 1 MiB.
    let body = format!(
        r#"{GROW}
      (loop $again
        (call $write (i32.const 1048576) (i32.const 1048576) (i32.const 600))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $again (i32.lt_u (local.get $i) (i32.const 257))))
      (i32.const 1024)"#
    );
    let (package, grant) = approved(json!({ "host_calls": 1000 }), with_body(&body));
    assert_eq!(
        run(&package, &grant).map(|_| ()),
        Err(PluginError::LimitExceeded { limit: Limit::ModelSize, allowed: MAX_MODEL_BYTES })
    );
}

#[test]
fn a_run_that_writes_no_model_is_refused() {
    let (package, grant) = approved(json!({}), with_body("(i32.const 1024)"));
    match run(&package, &grant) {
        Err(PluginError::InvalidInput(why)) => assert!(why.contains("no model"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_loss_report_that_is_not_valid_is_refused() {
    for report in ["not json", "[]", r#"{"summary":"a","extra":1}"#] {
        let (package, grant) = approved(json!({}), component("", &ok_data(report), &format!("{WRITE_MODEL} (i32.const 1024)")));
        assert!(matches!(run(&package, &grant), Err(PluginError::InvalidInput(_))), "{report}");
    }
}

#[test]
fn a_loss_report_over_1_mib_is_refused() {
    // The report is 1 MiB and 1 byte of zero bytes from 1 MiB on.
    let result = data(1024, &words(&[0, 1_048_576, 1_048_577]));
    let body = format!("{GROW} {WRITE_MODEL} (i32.const 1024)");
    let module = format!("{result}{}", data(3000, crate::MODEL));
    let (package, grant) = approved(json!({}), component("", &module, &body));
    assert_eq!(
        run(&package, &grant).map(|_| ()),
        Err(PluginError::LimitExceeded { limit: Limit::JsonSize, allowed: MAX_JSON_BYTES })
    );
}

#[test]
fn a_loss_report_with_too_many_items_is_refused() {
    let item = json!({ "severity": "info", "message": "m" });
    let report = json!({ "items": vec![item; MAX_LOSS_ITEMS + 1] }).to_string();
    let mut module = data(1024, &words(&[0, 8192, report.len() as u32]));
    module.push_str(&data(8192, report.as_bytes()));
    module.push_str(&data(3000, crate::MODEL));
    let (package, grant) = approved(json!({}), component("", &module, &format!("{WRITE_MODEL} (i32.const 1024)")));
    assert_eq!(
        run(&package, &grant).map(|_| ()),
        Err(PluginError::LimitExceeded { limit: Limit::LossItems, allowed: MAX_LOSS_ITEMS as u64 })
    );
}
