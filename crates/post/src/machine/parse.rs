//! The `.mch` reader: JSON in, Machine out, with the file-form grammar
//! documented in `assets/machines/AGENTS.md`. Refusals name their
//! reason (Prime Directive); unstated numbers read `None`.
//!
//! Provenance: our own parser, specced from the observable shape of a
//! machine file and RS-274/ISO 6983 axis-lettering convention.

use super::def::Machine;

/// The number a machine field reads as, with the unstated-limit law:
/// absent, null, non-numeric, or exactly zero reads `None` for a
/// rate (a broken rate is checked at the point of use). A travel is
/// read by `stated_travel`: a stated range with `max <= min` is a
/// refusal that names the axis, never a silent `None` (#4681).
pub(super) fn rate(v: Option<&serde_json::Value>) -> Option<f64> {
    let x = v?.as_f64()?;
    if x.is_finite() && x > 0.0 {
        Some(x)
    } else {
        None
    }
}

/// Length-unit factor: a file declaring inches multiplies every
/// distance - and every distance-per-minute - by 25.4 on the way in,
/// so the whole checker stays mm-only. No `units`, no `length`, null or
/// `"mm"` is mm; any other value refuses by name, never as mm (#8342).
pub(super) fn mm_factor(units: Option<&serde_json::Value>) -> Result<f64, String> {
    use serde_json::Value;
    let length = match units {
        None | Some(Value::Null) => return Ok(1.0),
        Some(Value::Object(u)) => u.get("length"),
        Some(other) => return Err(format!("machine file: kinematics.default.units must be an object, not {other}")),
    };
    match length {
        None | Some(Value::Null) => Ok(1.0),
        Some(Value::String(w)) if w == "mm" => Ok(1.0),
        Some(Value::String(w)) if w == "inch" || w == "inches" => Ok(25.4),
        Some(other) => Err(format!("machine file: kinematics.default.units.length must be mm or inch, not {other}")),
    }
}

/// The arc tolerance, a length in the file's unit, from the first alias
/// that is stated and not null. A value that is not a number refuses by
/// name (#8342); its range is judged by `limits`.
fn arc_tolerance(v: &serde_json::Value, f: f64) -> Result<Option<f64>, String> {
    const ALIASES: [(&str, &str); 4] = [
        ("/controller/arc_tolerance", "controller.arc_tolerance"),
        ("/controller/arcTolerance", "controller.arcTolerance"),
        ("/arc_tolerance", "arc_tolerance"),
        ("/arcTolerance", "arcTolerance"),
    ];
    for (at, name) in ALIASES {
        match v.pointer(at) {
            None | Some(serde_json::Value::Null) => {}
            Some(x) => {
                return x.as_f64().map(|t| Some(t * f)).ok_or_else(|| format!("machine file: {name} must be a length, not {x}"));
            }
        }
    }
    Ok(None)
}

/// Parse a `.mch` machine file. Malformed JSON refuses; a well-formed
/// file that describes nothing answers with an all-`None` Machine -
/// an empty machine checks nothing, which is the truth rather than a
/// silently stricter one. The holder library is the caller's (#828):
/// this door judges `tooling.default_holder` as a word only - the app's
/// reader passes its library through [`parse_mch_with`].
pub fn parse_mch(text: &str) -> Result<Machine, String> {
    parse_mch_with(text, None)
}

/// [`parse_mch`] with the caller's holder library (#828), so an unknown
/// default holder, or one off the stated mount, is refused by name.
pub fn parse_mch_with(text: &str, holders: Option<super::HolderLookup>) -> Result<Machine, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("machine file: {e}"))?;
    if !v.is_object() {
        return Err("machine file: expected a machine object".to_owned());
    }

    super::installation::check_input_form(&v)?;
    let general = v.pointer("/general");
    let mut m = Machine {
        model: text_of(general.and_then(|g| g.get("model"))),
        vendor: text_of(general.and_then(|g| g.get("vendor"))),
        controller_identity: super::installation::identity(&v)?,
        haas_control: super::installation::haas_control(&v)?,
        g_code_system: super::installation::g_code_system(&v)?,
        grbl_control: super::installation::grbl_control(&v)?,
        sinumerik_language: super::installation::sinumerik_language(&v)?,
        sinumerik_cycle832: super::installation::sinumerik_cycle832(&v)?,
        tool_change: super::installation::tool_change(&v)?,
        manual_change_verified: super::installation::manual_change_verified(&v)?,
        max_tool_number: super::installation::max_tool_number(&v)?,
        work_offset_max: super::installation::work_offset_max(&v)?,
        d_number: super::installation::d_number(&v)?,
        pallet_changer: super::installation::pallet_changer(&v)?,
        change_call: super::installation::change_call(&v)?,
        ..Default::default()
    };

    // The declared kind (M3.3 C) and its per-kind door rules.
    let declared = super::kind::declared_kind(&v)?;
    m.kind = declared.as_ref().map(|(_, w)| w.clone());
    m.operator_side = super::operator_side::parse(&v)?; // #2632

    // #828: the spindle mount and the default holder, refused by name.
    let (mount, holder) = super::tooling::parse_tooling(&v, holders).map_err(|e| format!("machine file: {e}"))?;
    m.spindle_mount = mount;
    m.default_holder = holder;
    m.reserved_tools = super::reservations::parse(&v).map_err(|e| format!("machine file: {e}"))?;

    // #760: optional controller coordinate rotation capability (`G68` / `ROT`).
    m.coordinate_rotation = match v.pointer("/controller/coordinate_rotation") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::Bool(b)) => Some(*b),
        Some(x) => {
            return Err(format!(
                "machine file: controller.coordinate_rotation must be true or false, not {x}"
            ));
        }
    };

    m.post = super::post_name::parse_post_name(&v).map_err(|e| format!("machine file: controller.post: {e}"))?;

    let kine = v.pointer("/kinematics/default/parts");
    let f = mm_factor(v.pointer("/kinematics/default/units"))?;
    m.arc_tolerance = arc_tolerance(&v, f)?;
    // #5763: the required path tolerance, a length in the file's unit; a bad value refuses by name.
    m.path_tolerance = match v.pointer("/controller/path_tolerance") {
        None | Some(serde_json::Value::Null) => None,
        Some(x) => match x.as_f64().map(|t| t * f) {
            Some(t) if t.is_finite() && t > 0.0 => Some(t),
            _ => {
                return Err(format!("machine file: controller.path_tolerance must be a length above 0, not {x}"));
            }
        },
    };
    // #131: keep the stated unit for the posts (the numbers stay mm).
    let length = v.pointer("/kinematics/default/units/length").and_then(|u| u.as_str());
    if matches!(length, Some("inch" | "inches")) {
        m.units = Some("inch".to_owned());
    }

    // #4587: the marking head of a sheet machine, lengths in the file's unit.
    m.marking_head = super::marking_head::parse(&v, f).map_err(|e| format!("machine file: {e}"))?;
    if let Some(why) = super::marking_head::refusal(&m) {
        return Err(format!("machine file: {why}"));
    }

    // #530: the EDM section - only an EDM kind states one, and only
    // its own kind's keys; anything else refuses the file by name.
    m.edm = super::edm::parse_edm(v.get("edm"), f, declared.map(|(k, _)| k))?;
    // #533: the control's own words (D5), read beside the section.
    m.edm_codes = super::edm_codes::parse_codes(v.get("edm"))?;
    let tr_err = |(k, r): (String, String)| format!("machine file: {k}: {r}");
    m.controller_rtcp = super::trunnion::controller_rtcp(&v).map_err(tr_err)?;
    m.sign_convention = super::trunnion::machine_sign_convention(&v).map_err(tr_err)?;

    if let Some(parts) = kine {
        super::parse_parts::read(&v, parts, f, &mut m)?;
    }
    Ok(m)
}

fn text_of(v: Option<&serde_json::Value>) -> String {
    v.and_then(|x| x.as_str()).unwrap_or("unknown").to_owned()
}

pub(super) fn scale(v: Option<f64>, f: f64) -> Option<f64> {
    v.map(|x| x * f)
}

/// Refuse stated numeric machine limits that are not readable numbers (e.g.
/// `"max_speed": "4500"`, `"max_tool_length": "120"`, `"direction": "reversed"`),
/// for callers that do not depend on `camcraft-app`'s full validator (`post`,
/// `camcraft-sim check`) (#9791).
pub fn validate_stated_limits(text: &str) -> Result<(), String> {
    use serde_json::Value;
    let v: Value = serde_json::from_str(text).map_err(|e| format!("machine file: not readable JSON ({e})"))?;
    fn pos(key: &str, x: Option<&Value>) -> Result<(), String> {
        let Some(x) = x.filter(|x| !x.is_null()) else { return Ok(()) };
        if x.as_f64().is_some_and(|n| n.is_finite() && n > 0.0) {
            Ok(())
        } else {
            Err(format!("machine file: {key} must be a number above 0, not {x}"))
        }
    }
    fn non_neg(key: &str, x: Option<&Value>) -> Result<(), String> {
        let Some(x) = x.filter(|x| !x.is_null()) else { return Ok(()) };
        if x.as_f64().is_some_and(|n| n.is_finite() && n >= 0.0) {
            Ok(())
        } else {
            Err(format!("machine file: {key} must be a number >= 0, not {x}"))
        }
    }
    fn walk_parts(parts: Option<&Value>) -> Result<(), String> {
        let Some(arr) = parts.and_then(Value::as_array) else { return Ok(()) };
        for p in arr {
            let ty = p.get("type").and_then(Value::as_str);
            let name = p.get("name").and_then(Value::as_str).or_else(|| p.get("id").and_then(Value::as_str)).unwrap_or("");
            if ty == Some("head") {
                if let Some(sp) = p.get("spindle").filter(|s| !s.is_null()) {
                    for k in ["min_speed", "max_speed", "power"] {
                        pos(&format!("spindle {k}"), sp.get(k))?;
                    }
                    for k in ["body_diameter", "body_length"] {
                        non_neg(&format!("spindle {k}"), sp.get(k))?;
                    }
                    if let Some(ranges) = sp.get("ranges").and_then(Value::as_array) {
                        for (i, r) in ranges.iter().enumerate() {
                            pos(&format!("spindle range {} min_speed", i + 1), r.get("min_speed"))?;
                            pos(&format!("spindle range {} max_speed", i + 1), r.get("max_speed"))?;
                        }
                    }
                }
                if let Some(ts) = p.get("tool_station").filter(|t| !t.is_null()) {
                    for k in ["max_tool_length", "max_tool_diameter"] {
                        non_neg(&format!("tool_station {k}"), ts.get(k))?;
                    }
                }
            }
            if matches!(ty, Some("linear" | "rotary")) && !name.is_empty() {
                pos(&format!("{name} resolution"), p.get("resolution"))?;
                if ty == Some("linear") {
                    pos(&format!("{name} stroke"), p.get("stroke"))?;
                } else if let Some(d) = p.get("direction").filter(|d| !d.is_null())
                    && !matches!(d.as_f64(), Some(1.0 | -1.0))
                {
                    return Err(format!("machine file: {name} direction must be +1 or -1, not {d}"));
                }
            }
            walk_parts(p.get("parts"))?;
        }
        Ok(())
    }
    walk_parts(v.pointer("/kinematics/default/parts"))?;
    if let Some(parts) = v.pointer("/controller/synced_configuration/parts").and_then(Value::as_object) {
        for (ax, entry) in parts {
            pos(&format!("{ax} feed (max_normal_speed)"), entry.get("max_normal_speed"))?;
            pos(&format!("{ax} rapid (max_rapid_speed)"), entry.get("max_rapid_speed"))?;
        }
    }
    Ok(())
}

