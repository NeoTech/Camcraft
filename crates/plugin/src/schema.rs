//! The input schema of an entry: the check against the subset that the host can draw as a dialog, the
//! `x-camcraft-*` annotations, and the order of the properties (as written, or as the manifest gives it in
//! `input_property_order`).
//! Provenance: JSON Schema 2020-12 (json-schema.org, Validation vocabulary), only a small subset; JSON
//! Pointer is RFC 6901; the `input_property_order` shape and the `x-<host>-field-order` annotation mirror
//! SolidCraft's published plugin manifest (MIT OR Apache-2.0). Written fresh.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::PluginError;
use crate::json_scan::KeyOrders;

/// The most properties in a drawable input schema.
pub const MAX_SCHEMA_PROPERTIES: usize = 64;
/// The prefix of CamCraft's own schema annotations.
const OUR_PREFIX: &str = "x-camcraft-";
/// The prefix of SolidCraft's schema annotations, which this host does not read.
const THEIR_PREFIX: &str = "x-solidcraft-";
/// The annotation that says the dialog shows the fields in their declared order. Its value is `declared`.
const FIELD_ORDER: &str = "x-camcraft-field-order";

/// Can the host draw the entry's input schema as a dialog?
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawable {
    Yes,
    /// The schema is kept, but the host cannot draw it. The text says why.
    No(String),
}

/// Refuses an unknown `x-camcraft-*` annotation, and an `x-camcraft-field-order` that is not `declared`,
/// anywhere in the schema. `at` is the path of the schema.
pub(crate) fn check_annotations(schema: &Value, at: &str) -> Result<(), PluginError> {
    match schema {
        Value::Object(map) => {
            for (key, value) in map {
                let path = format!("{at}.{key}");
                if key == FIELD_ORDER {
                    if value.as_str() != Some("declared") {
                        return Err(PluginError::manifest(path, "must be \"declared\" when it is given"));
                    }
                } else if key.starts_with(OUR_PREFIX) {
                    return Err(PluginError::manifest(path, format!("is not an annotation of this host; it reads {FIELD_ORDER}")));
                }
                check_annotations(value, &path)?;
            }
            Ok(())
        }
        Value::Array(items) => items.iter().enumerate().try_for_each(|(i, v)| check_annotations(v, &format!("{at}[{i}]"))),
        _ => Ok(()),
    }
}

/// The schema subset that a dialog can show: `type: object` with `properties` of the kinds boolean,
/// integer, number, string, or a string `enum`. Anything else is kept and flagged.
pub fn drawable(schema: &Value) -> Drawable {
    match check_schema(schema) {
        Ok(()) => Drawable::Yes,
        Err(why) => Drawable::No(why),
    }
}

const TOP_KEYS: [&str; 5] = ["type", "properties", "required", "title", "description"];
const PROPERTY_KEYS: [&str; 7] = ["type", "enum", "title", "description", "default", "minimum", "maximum"];

/// The first key of `object` that a dialog does not draw. Our own annotations are read, not drawn.
fn undrawn_key(object: &Map<String, Value>, known: &[&str]) -> Option<String> {
    let key = object.keys().find(|k| !known.contains(&k.as_str()) && !k.starts_with(OUR_PREFIX))?;
    Some(if key.starts_with(THEIR_PREFIX) {
        format!("the annotation `{key}` is SolidCraft's; this host reads {OUR_PREFIX}* annotations")
    } else {
        format!("the keyword `{key}` is not drawn")
    })
}

fn check_schema(schema: &Value) -> Result<(), String> {
    let top = schema.as_object().ok_or("the schema is not an object")?;
    if let Some(why) = undrawn_key(top, &TOP_KEYS) {
        return Err(why);
    }
    if top.get("type").and_then(Value::as_str) != Some("object") {
        return Err("the schema must have `type: object`".into());
    }
    let empty = Map::new();
    let properties = match top.get("properties") {
        None => &empty,
        Some(Value::Object(p)) => p,
        Some(_) => return Err("`properties` is not an object".into()),
    };
    if properties.len() > MAX_SCHEMA_PROPERTIES {
        return Err(format!("more than {MAX_SCHEMA_PROPERTIES} properties"));
    }
    for (name, property) in properties {
        check_property(property).map_err(|why| format!("property `{name}`: {why}"))?;
    }
    if let Some(required) = top.get("required") {
        let names = required.as_array().ok_or("`required` is not an array")?;
        for name in names {
            let name = name.as_str().ok_or("`required` has an item that is not a string")?;
            if !properties.contains_key(name) {
                return Err(format!("`required` names `{name}`, which is not a property"));
            }
        }
    }
    Ok(())
}

fn check_property(property: &Value) -> Result<(), String> {
    let object = property.as_object().ok_or("not an object")?;
    if let Some(why) = undrawn_key(object, &PROPERTY_KEYS) {
        return Err(why);
    }
    if let Some(choices) = object.get("enum") {
        let choices = choices.as_array().ok_or("`enum` is not an array")?;
        if choices.is_empty() || !choices.iter().all(Value::is_string) {
            return Err("`enum` must be a list of one or more strings".into());
        }
        return match object.get("type").map(Value::as_str) {
            None | Some(Some("string")) => Ok(()),
            Some(_) => Err("an `enum` must have `type: string` or no type".into()),
        };
    }
    match object.get("type").and_then(Value::as_str) {
        Some("boolean" | "integer" | "number" | "string") => Ok(()),
        Some(other) => Err(format!("the type `{other}` is not drawn")),
        None => Err("there is no `type`".into()),
    }
}

/// The written order of the properties of each object schema in `schema`, found through `properties`.
/// `base` is the JSON Pointer of the schema in `plugin.json`; the keys of the result are relative to it.
pub(crate) fn declared_order(schema: &Value, base: &str, orders: &KeyOrders) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    walk(schema, base, "", orders, &mut out);
    out
}

fn walk(node: &Value, base: &str, at: &str, orders: &KeyOrders, out: &mut BTreeMap<String, Vec<String>>) {
    let Some(Value::Object(properties)) = node.get("properties") else {
        return;
    };
    let written = orders.get(&format!("{base}{at}/properties")).cloned().unwrap_or_default();
    let names: Vec<String> = written.into_iter().filter(|n| properties.contains_key(n)).collect();
    if !names.is_empty() {
        out.insert(at.to_string(), names);
    }
    for (name, child) in properties {
        let escaped = name.replace('~', "~0").replace('/', "~1");
        walk(child, base, &format!("{at}/properties/{escaped}"), orders, out);
    }
}

/// Checks an `input_property_order` that the manifest gives: an object whose keys are JSON Pointers to object
/// schemas in `schema` that have `properties`, each with a list of distinct property names of that schema.
pub(crate) fn checked_order(schema: &Value, given: &Value, at: &str) -> Result<BTreeMap<String, Vec<String>>, PluginError> {
    let refuse = |why: String| PluginError::manifest(at, why);
    let object = given.as_object().ok_or_else(|| refuse("must be an object of JSON Pointers to name lists".into()))?;
    let mut out = BTreeMap::new();
    for (pointer, names) in object {
        let shown: String = pointer.chars().take(64).collect();
        let properties = schema
            .pointer(pointer)
            .and_then(|node| node.get("properties"))
            .and_then(Value::as_object)
            .ok_or_else(|| refuse(format!("`{shown}` is not an object schema with properties in input_schema")))?;
        let names = names.as_array().ok_or_else(|| refuse(format!("`{shown}` must have a list of names")))?;
        let mut list: Vec<String> = Vec::with_capacity(names.len());
        for name in names {
            let name = name.as_str().ok_or_else(|| refuse(format!("`{shown}` has a name that is not a string")))?;
            if !properties.contains_key(name) || list.iter().any(|n| n == name) {
                let name: String = name.chars().take(64).collect();
                return Err(refuse(format!("`{shown}`: `{name}` is not a property, or it is listed two times")));
            }
            list.push(name.to_string());
        }
        if !list.is_empty() {
            out.insert(pointer.clone(), list);
        }
    }
    Ok(out)
}
