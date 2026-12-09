//! Manifest limits: defaults, the ceilings of the importer kind, and refusals.

use camcraft_plugin::{EntryKind, Limit, Limits, PluginError};
use serde_json::json;

use crate::{parse, refused_field, with};

#[test]
fn limits_in_the_manifest_replace_the_defaults() {
    let limits = json!({ "fuel": 50_000_000, "deadline_ms": 600_000, "memory_mib": 256 });
    let m = parse(&with("/runtime/limits", Some(limits))).expect("valid");
    assert_eq!(
        m.runtime.limits,
        Limits { fuel: 50_000_000, memory_mib: 256, deadline_ms: 600_000, host_calls: 256, stack_kib: 512 }
    );
}

#[test]
fn a_limit_over_the_ceiling_is_refused_with_its_values() {
    let ceiling = Limits::ceiling(EntryKind::Importer);
    assert_eq!(ceiling.deadline_ms, 600_000);
    // 16 MiB of guest stack: a real decoder needed about that much in SolidCraft's measurement.
    assert_eq!(ceiling.stack_kib, 16_384);
    let cases = [
        ("deadline_ms", Limit::Deadline, 600_001, ceiling.deadline_ms),
        ("fuel", Limit::Fuel, ceiling.fuel + 1, ceiling.fuel),
        ("memory_mib", Limit::Memory, 4_097, ceiling.memory_mib),
        ("host_calls", Limit::HostCalls, ceiling.host_calls + 1, ceiling.host_calls),
        ("stack_kib", Limit::Stack, 16_385, ceiling.stack_kib),
    ];
    for (name, limit, requested, allowed) in cases {
        let result = parse(&with("/runtime/limits", Some(json!({ name: requested }))));
        assert_eq!(result, Err(PluginError::OverCeiling { limit, requested, allowed }), "{name}");
    }
    let err = PluginError::OverCeiling { limit: Limit::Deadline, requested: 600_001, allowed: 600_000 };
    assert_eq!(err.to_string(), "deadline_ms 600001 is more than the allowed 600000");
}

#[test]
fn a_limit_of_zero_or_not_a_whole_number_is_refused() {
    for bad in [json!(0), json!(-1), json!(1.5), json!("100")] {
        let result = parse(&with("/runtime/limits", Some(json!({ "fuel": bad }))));
        assert_eq!(refused_field(result), "runtime.limits.fuel", "{bad}");
    }
    assert_eq!(refused_field(parse(&with("/runtime/limits", Some(json!(5))))), "runtime.limits");
}
