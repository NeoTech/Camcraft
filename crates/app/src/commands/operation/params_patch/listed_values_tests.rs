//! #9747: default values omitted on save by `skip_serializing_if` must remain
//! accepted by `params_patch` (both on create and when resetting from another
//! value), while misspelled keys and wrong enum words stay refused.
//! Provenance: the 9-row table of issue #9747.

use super::patched_with;
use crate::operation::{OpType, seed_params};
use serde_json::{Value, json};

#[test]
fn listed_default_values_of_all_nine_rows_are_accepted_and_round_trip() {
    let rows: &[(OpType, Value, Value)] = &[
        (OpType::Face, json!({ "holes": "lift" }), json!({ "holes": "through" })),
        (OpType::Part, json!({ "kept": "cut_off" }), json!({ "kept": "chuck" })),
        (OpType::PlasmaProfile, json!({ "lead_in_style": "arc" }), json!({ "lead_in_style": { "angled": 30.0 } })),
        (OpType::PlasmaProfile, json!({ "lead_out_style": "arc" }), json!({ "lead_out_style": { "angled": 30.0 } })),
        (OpType::WaterjetProfile, json!({ "lead_in_style": "arc" }), json!({ "lead_in_style": { "angled": 30.0 } })),
        (OpType::WaterjetProfile, json!({ "lead_out_style": "arc" }), json!({ "lead_out_style": { "angled": 30.0 } })),
        (OpType::LaserProfile, json!({ "lead_in_style": "arc" }), json!({ "lead_in_style": { "angled": 30.0 } })),
        (OpType::LaserProfile, json!({ "lead_out_style": "arc" }), json!({ "lead_out_style": { "angled": 30.0 } })),
        (OpType::SinkerBurn, json!({ "pass": "single" }), json!({ "pass": "rough" })),
        (OpType::SinkerSideBurn, json!({ "pass": "single" }), json!({ "pass": "rough" })),
        (OpType::RotaryFlow, json!({ "link_style": "lift" }), json!({ "link_style": "spiral" })),
        (OpType::WireContour, json!({ "clearance": 1.0 }), json!({ "clearance": 2.5 })),
        (OpType::WireContour, json!({ "compensation": "computer" }), json!({ "compensation": "control" })),
    ];
    for (kind, default_patch, other_patch) in rows {
        let base = seed_params(kind.ordinal());
        let p = patched_with(&base, default_patch, None)
            .unwrap_or_else(|e| panic!("{kind:?} {default_patch}: {e}"));
        assert_eq!(p, base, "{kind:?} {default_patch} must equal seed");

        let edited = patched_with(&p, other_patch, None)
            .unwrap_or_else(|e| panic!("{kind:?} {other_patch}: {e}"));
        let reset = patched_with(&edited, default_patch, None)
            .unwrap_or_else(|e| panic!("{kind:?} reset {default_patch}: {e}"));
        assert_eq!(reset, base, "{kind:?} reset {default_patch} must equal seed");
    }
}

#[test]
fn misspelled_keys_and_wrong_words_stay_refused() {
    let plasma = seed_params(OpType::PlasmaProfile.ordinal());
    let err = patched_with(&plasma, &json!({ "lead_in_stile": "arc" }), None).expect_err("misspelled key");
    assert!(err.contains("unknown field lead_in_stile"), "{err}");
    let err = patched_with(&plasma, &json!({ "lead_in_style": "Arc" }), None).expect_err("wrong case");
    assert!(!err.is_empty(), "{err}");

    let wire = seed_params(OpType::WireContour.ordinal());
    let err = patched_with(&wire, &json!({ "compensaton": "computer" }), None).expect_err("misspelled key");
    assert!(err.contains("unknown field compensaton"), "{err}");
    let err = patched_with(&wire, &json!({ "compensation": "Computer" }), None).expect_err("wrong case");
    assert!(!err.is_empty(), "{err}");
}
