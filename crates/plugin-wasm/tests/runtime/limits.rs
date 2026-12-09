//! Each run limit stops a run with `limit exceeded` and the name of that limit, never with a crash.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use camcraft_plugin::{Limit, MAX_JSON_BYTES, PluginError};
use camcraft_plugin_wasm::{MemorySource, RunControl, run_importer};
use serde_json::json;

use crate::{WRITE_MODEL, approved, component, good_data, mesh_file, run, with_body};

const FOREVER: &str = "(loop $forever (br $forever)) (i32.const 1024)";

#[test]
fn a_trap_is_a_trap() {
    let (package, grant) = approved(json!({}), with_body("unreachable"));
    assert!(matches!(run(&package, &grant), Err(PluginError::Trap(_))));
}

#[test]
fn an_endless_loop_runs_out_of_fuel() {
    let (package, grant) = approved(json!({}), with_body(FOREVER));
    assert_eq!(
        run(&package, &grant).map(|_| ()),
        Err(PluginError::LimitExceeded { limit: Limit::Fuel, allowed: 10_000_000 })
    );
}

#[test]
fn with_much_fuel_the_deadline_stops_the_loop() {
    let limits = json!({ "fuel": 1_000_000_000_000u64, "deadline_ms": 200 });
    let (package, grant) = approved(limits, with_body(FOREVER));
    let start = Instant::now();
    let result = run(&package, &grant);
    let took = start.elapsed();
    assert_eq!(result.map(|_| ()), Err(PluginError::LimitExceeded { limit: Limit::Deadline, allowed: 200 }));
    assert!(took >= Duration::from_millis(200) && took < Duration::from_secs(10), "{took:?}");
}

#[test]
fn a_cancel_stops_the_loop() {
    let limits = json!({ "fuel": 1_000_000_000_000u64, "deadline_ms": 60_000 });
    let (package, grant) = approved(limits, with_body(FOREVER));
    let control = RunControl::default();
    let cancel = control.cancel.clone();
    let setter = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        cancel.store(true, Ordering::Relaxed);
    });
    let source = Box::new(MemorySource::new("empty.tmesh", Vec::new()));
    let result = run_importer(&package, &grant, source, "mesh", "{}", &control);
    setter.join().expect("setter");
    assert_eq!(result.map(|_| ()), Err(PluginError::Cancelled));
}

#[test]
fn memory_growth_over_the_limit_stops_the_run() {
    // 2000 pages are 125 MiB; the default limit is 64 MiB.
    let grow = |pages: u32| with_body(&format!("(drop (memory.grow (i32.const {pages}))) {WRITE_MODEL} (i32.const 1024)"));
    let (package, grant) = approved(json!({}), grow(2000));
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::LimitExceeded { limit: Limit::Memory, allowed: 64 }));
    // A narrower grant applies: 4 MiB stops a growth to 5 MiB.
    let (package, mut grant) = approved(json!({}), grow(76));
    assert!(run(&package, &grant).is_ok(), "5 MiB is inside the default 64 MiB");
    grant.limits.memory_mib = Some(4);
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::LimitExceeded { limit: Limit::Memory, allowed: 4 }));
}

#[test]
fn too_many_host_calls_stop_the_run() {
    let body = format!(
        r#"
      (loop $again
        (drop (call $cancelled))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $again (i32.lt_u (local.get $i) (i32.const 1000))))
      {WRITE_MODEL}
      (i32.const 1024)
    "#
    );
    let (package, grant) = approved(json!({}), with_body(&body));
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::LimitExceeded { limit: Limit::HostCalls, allowed: 256 }));
    let (package, grant) = approved(json!({ "host_calls": 2000 }), with_body(&body));
    assert!(run(&package, &grant).is_ok(), "1001 calls are inside 2000");
}

#[test]
fn the_stack_limit_is_the_granted_one() {
    // A recursion 16,000 calls deep: about 750 KiB of stack (measured: about 48 bytes for each call). It does
    // not fit in the default 512 KiB, and it fits in 1,024 KiB.
    let down = "(func $down (param i32) (result i32) (if (result i32) (i32.eqz (local.get 0)) (then (i32.const 0)) \
                (else (i32.add (i32.const 1) (call $down (i32.sub (local.get 0) (i32.const 1)))))))";
    let module = format!("{}\n{down}", good_data());
    let body = format!("(drop (call $down (i32.const 16000))) {WRITE_MODEL} (i32.const 1024)");
    let (package, grant) = approved(json!({ "stack_kib": 1024 }), component("", &module, &body));
    assert!(run(&package, &grant).is_ok(), "16,000 calls fit in 1,024 KiB");
    let (package, grant) = approved(json!({}), component("", &module, &body));
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::LimitExceeded { limit: Limit::Stack, allowed: 512 }));
}

#[test]
fn an_importer_can_be_granted_16_mib_of_stack() {
    // A recursion 100,000 calls deep: about 4.7 MiB of stack (about 48 bytes for each call). It is over
    // the old ceiling of 1,024 KiB, and it fits in the new importer ceiling of 16,384 KiB.
    let down = "(func $down (param i32) (result i32) (if (result i32) (i32.eqz (local.get 0)) (then (i32.const 0)) \
                (else (i32.add (i32.const 1) (call $down (i32.sub (local.get 0) (i32.const 1)))))))";
    let module = format!("{}\n{down}", good_data());
    let body = format!("(drop (call $down (i32.const 100000))) {WRITE_MODEL} (i32.const 1024)");
    let (package, grant) = approved(json!({ "stack_kib": 16384 }), component("", &module, &body));
    let got = run(&package, &grant).map(|_| ());
    assert_eq!(got, Ok(()), "100,000 calls fit in 16,384 KiB");
    let (package, grant) = approved(json!({ "stack_kib": 1024 }), component("", &module, &body));
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::LimitExceeded { limit: Limit::Stack, allowed: 1024 }));
}

#[test]
fn deep_recursion_is_a_stack_limit() {
    let module = format!("{}\n(func $deep (param i32) (result i32) (call $deep (i32.add (local.get 0) (i32.const 1))))", good_data());
    let (package, grant) = approved(json!({}), component("", &module, "(drop (call $deep (i32.const 0))) (i32.const 1024)"));
    assert_eq!(run(&package, &grant).map(|_| ()), Err(PluginError::LimitExceeded { limit: Limit::Stack, allowed: 512 }));
}

#[test]
fn options_over_1_mib_or_not_an_object_are_refused_before_the_run() {
    let (package, grant) = approved(json!({}), with_body("unreachable"));
    let big = format!("{{\"text\":\"{}\"}}", "a".repeat(MAX_JSON_BYTES as usize));
    let result = run_importer(&package, &grant, mesh_file(), "mesh", &big, &RunControl::default());
    assert_eq!(result.map(|_| ()), Err(PluginError::LimitExceeded { limit: Limit::JsonSize, allowed: MAX_JSON_BYTES }));
    for bad in ["[1]", "1", "{", ""] {
        let result = run_importer(&package, &grant, mesh_file(), "mesh", bad, &RunControl::default());
        assert!(matches!(result, Err(PluginError::InvalidInput(_))), "{bad}: {result:?}");
    }
}

