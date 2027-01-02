//! Two word readers of the intermediate stream's parser (`cnc::parse`):
//! a cycle record's kind name and a `PARAM` value. Moved out of `cnc.rs`
//! unchanged (#6684, the 400-line law).
//!
//! Provenance: our own line format (`docs/CNC-INTERMEDIATE.md`); the cycle
//! names are the RS-274 canned cycles they post to.

use crate::cl::CycleKind;
use serde_json::{json, Value};

pub(super) fn cycle_kind(name: &str) -> Option<CycleKind> {
    Some(match name.to_ascii_uppercase().as_str() {
        "SPOT" => CycleKind::Spot,
        "DRILL" => CycleKind::Drill,
        "PECK" => CycleKind::Peck,
        "DEEP" => CycleKind::Deep,
        "TAP" => CycleKind::Tap,
        "FLOATINGTAP" => CycleKind::FloatingTap,
        "BORE" => CycleKind::Bore,
        "BACKBORE" => CycleKind::BackBore,
        "REAM" => CycleKind::Ream,
        "FINEBORE" => CycleKind::FineBore,
        _ => return None,
    })
}

pub(super) fn param_value(v: &str) -> Value {
    let t = v.trim();
    if t.eq_ignore_ascii_case("true") {
        return json!(true);
    }
    if t.eq_ignore_ascii_case("false") {
        return json!(false);
    }
    if let Ok(n) = t.parse::<f64>()
        && n.is_finite()
    {
        return json!(n);
    }
    json!(t.trim_matches('"'))
}
