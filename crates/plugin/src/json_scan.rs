//! The first read of `plugin.json`: JSON text to a `serde_json::Value`, with a refusal of each key that one
//! object gives two times, and the order of the keys of each object. A plain `serde_json` read keeps the last
//! of two equal keys and drops the first without a word, so the review could see a value that does not run.
//! Provenance: RFC 8259 section 4 (names in an object "SHOULD be unique"); serde's `DeserializeSeed` and
//! `Visitor` traits (docs.rs/serde). Written fresh for CamCraft.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserializer;
use serde::de::{DeserializeSeed, Error as _, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

use crate::PluginError;

/// The keys of each object in their written order, by the JSON Pointer of the object ("" is the root).
pub(crate) type KeyOrders = BTreeMap<String, Vec<String>>;

/// Reads `bytes` as one JSON value. Refuses text that is not JSON, and a key that one object gives two
/// times (compared after the escapes are read, so `"name"` is `"name"`), with the path of that key.
pub(crate) fn read(bytes: &[u8]) -> Result<(Value, KeyOrders), PluginError> {
    let found = Found::default();
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let seed = Seed { found: &found, pointer: String::new(), path: String::new() };
    let value = seed.deserialize(&mut deserializer).and_then(|v| deserializer.end().map(|()| v));
    let Found { duplicate, orders } = found;
    match (value, duplicate.into_inner()) {
        (_, Some(path)) => Err(PluginError::manifest(path, "is given two times; plugin.json must not repeat a key")),
        (Ok(value), None) => Ok((value, orders.into_inner())),
        (Err(e), None) => Err(PluginError::manifest("plugin.json", format!("is not JSON: {e}"))),
    }
}

/// What the walk found: the first repeated key, and the key orders.
#[derive(Default)]
struct Found {
    duplicate: RefCell<Option<String>>,
    orders: RefCell<KeyOrders>,
}

/// One value of the walk, at its JSON Pointer and its display path (`runtime.entries[0].kind`).
struct Seed<'f> {
    found: &'f Found,
    pointer: String,
    path: String,
}

impl Seed<'_> {
    fn child_key(&self, key: &str) -> Seed<'_> {
        let escaped = key.replace('~', "~0").replace('/', "~1");
        let path = if self.path.is_empty() { key.to_string() } else { format!("{}.{key}", self.path) };
        Seed { found: self.found, pointer: format!("{}/{escaped}", self.pointer), path }
    }

    fn child_index(&self, index: usize) -> Seed<'_> {
        Seed { found: self.found, pointer: format!("{}/{index}", self.pointer), path: format!("{}[{index}]", self.path) }
    }
}

impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Seed<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(Value::Number(v.into()))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(Value::Number(v.into()))
    }

    fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Value, E> {
        Number::from_f64(v).map(Value::Number).ok_or_else(|| E::custom("a number is not finite"))
    }

    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_string()))
    }

    fn visit_string<E>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(self.child_index(items.len()))? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        let mut seen = BTreeSet::new();
        let mut order = Vec::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key.clone()) {
                let child = self.child_key(&key);
                self.found.duplicate.borrow_mut().get_or_insert(child.path);
                return Err(A::Error::custom("a key is given two times"));
            }
            let value = map.next_value_seed(self.child_key(&key))?;
            order.push(key.clone());
            object.insert(key, value);
        }
        self.found.orders.borrow_mut().insert(self.pointer, order);
        Ok(Value::Object(object))
    }
}
