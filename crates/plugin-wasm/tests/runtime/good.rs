//! A good importer gives its model bytes, its loss report and its log; an error of the plugin is its own
//! refusal.

use std::sync::atomic::Ordering;

use camcraft_plugin::PluginError;
use camcraft_plugin_wasm::{LogLevel, LogLine, RunControl, run_importer};
use serde_json::json;

use crate::{GOOD_BODY, MODEL, approved, component, data, mesh_file, run, with_body, words};

#[test]
fn a_good_importer_gives_its_model_and_its_loss_report() {
    let (package, grant) = approved(json!({}), with_body(GOOD_BODY));
    let control = RunControl::default();
    let out = run_importer(&package, &grant, mesh_file(), "mesh", "{\"scale\":2}", &control).expect("the import runs");
    assert_eq!(out.model, MODEL);
    assert_eq!(out.loss_report.summary, "colours were not carried over");
    assert!(out.loss_report.items.is_empty());
    assert_eq!(
        out.log,
        [
            LogLine { level: LogLevel::Info, text: "MESH".into() },
            LogLine { level: LogLevel::Debug, text: "part.tmesh".into() },
        ]
    );
    assert_eq!(f32::from_bits(control.progress.load(Ordering::Relaxed)), 1.0);
    assert_eq!(control.message.lock().map(|m| m.clone()).unwrap_or_default(), "solid");
}

#[test]
fn the_clock_counts_from_the_start_of_the_run() {
    // The body traps when clock.now is 1 s or more: a run of a few milliseconds is far below.
    let body = format!(
        "(if (i64.ge_u (call $now) (i64.const 1000)) (then unreachable)) {} (i32.const 1024)",
        crate::WRITE_MODEL
    );
    let (package, grant) = approved(json!({}), with_body(&body));
    assert!(run(&package, &grant).is_ok());
}

#[test]
fn an_unsupported_error_of_the_plugin_is_unsupported() {
    // ok = 1 (error), case 6 (unsupported), text "newer file version" at 4000.
    let text = "newer file version";
    let mut module = data(1024, &words(&[1, 6, 4000, text.len() as u32]));
    module.push_str(&data(4000, text.as_bytes()));
    let (package, grant) = approved(json!({}), component("", &module, "(i32.const 1024)"));
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::Unsupported(text.into())));
}

#[test]
fn an_invalid_input_error_names_its_field() {
    // ok = 1, case 3 (invalid-input), field "header" at 4000, reason "bad magic" at 4100.
    let mut module = data(1024, &words(&[1, 3, 4000, 6, 4100, 9]));
    module.push_str(&data(4000, b"header"));
    module.push_str(&data(4100, b"bad magic"));
    let (package, grant) = approved(json!({}), component("", &module, "(i32.const 1024)"));
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::InvalidInput("header: bad magic".into())));
}

#[test]
fn a_cancelled_error_of_the_plugin_is_cancelled() {
    let module = data(1024, &words(&[1, 5]));
    let (package, grant) = approved(json!({}), component("", &module, "(i32.const 1024)"));
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::Cancelled));
}
