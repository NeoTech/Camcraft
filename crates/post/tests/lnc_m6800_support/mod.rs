//! Synthetic installation for #9378, based on CamCraft's test VMC.
//! Gate map: covers assets/posts/lnc-m6800.cps in the mill post suites.

use serde_json::{Value, json};

pub fn machine() -> Value {
    let mut m: Value =
        serde_json::from_str(include_str!("../../../../assets/machines/3axis-vmc.mch")).unwrap();
    m["name"] = json!("SYIL X7");
    m["kind"] = json!("mill");
    m["controller"] = json!({"identity":{"model":"LNC M6800","nc_software":"synthetic"}});
    m["tooling"] = json!({"tool_change":"changer","max_tool_number":16});
    m["safeRetractZ"] = json!(-2.5);
    m
}

pub fn options() -> Value {
    json!({"verifiedM6800Software":"synthetic", "verifiedControlUnits":"mm"})
}
