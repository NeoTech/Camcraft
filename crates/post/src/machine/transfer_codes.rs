// Provenance: clean-room `.mch` field (#4599 part d), specced in docs/decisions/4599-sub-spindle.md 4.3
// (revision 4: the machine words are machine data). The step list is the public pick-off sequence
// of a sub-spindle lathe (machine-tool handbook practice); the key names are ours.

//! The hand-off words of a work spindle (#4599 part d).
//!
//! A work spindle may state `"transfer": { "sync_on", "sync_off", "phase_sync", "phase_address",
//! "clamp", "unclamp", "torque_skip", "catcher" }`. Each value is one word of the control, as
//! the builder states it (for example an M code). Builders of sub-spindle lathes use different
//! codes for these steps on the same control, so the post never has a constant for them. A key
//! that is not stated is a step the machine file does not say how to do: the post refuses a
//! transfer that uses that step, by name. An unknown key, or a value that is not one word, is
//! refused when the file is read.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The stated hand-off words of one work spindle. `None`: not stated.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferCodes {
    /// Spindle synchronisation on (the receiving spindle follows the main spindle's speed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_on: Option<String>,
    /// Spindle synchronisation off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_off: Option<String>,
    /// Phase synchronisation on (the C angle of the two spindles is held).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_sync: Option<String>,
    /// The address letter that carries the phase angle on the phase word's block (for example `R`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_address: Option<String>,
    /// Close the receiving spindle's chuck.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clamp: Option<String>,
    /// Open the receiving spindle's chuck.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unclamp: Option<String>,
    /// The torque-limit (push-off) check of the seat check and the sever check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub torque_skip: Option<String>,
    /// Put the part catcher in for the unload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catcher: Option<String>,
}

/// The `.mch` keys, in file order, with the script's names.
pub const TRANSFER_KEYS: [(&str, &str); 8] = [
    ("sync_on", "syncOn"),
    ("sync_off", "syncOff"),
    ("phase_sync", "phaseSync"),
    ("phase_address", "phaseAddress"),
    ("clamp", "clamp"),
    ("unclamp", "unclamp"),
    ("torque_skip", "torqueSkip"),
    ("catcher", "catcher"),
];

impl TransferCodes {
    fn slot(&mut self, key: &str) -> Option<&mut Option<String>> {
        Some(match key {
            "sync_on" => &mut self.sync_on,
            "sync_off" => &mut self.sync_off,
            "phase_sync" => &mut self.phase_sync,
            "phase_address" => &mut self.phase_address,
            "clamp" => &mut self.clamp,
            "unclamp" => &mut self.unclamp,
            "torque_skip" => &mut self.torque_skip,
            "catcher" => &mut self.catcher,
            _ => return None,
        })
    }

    fn get(&self, key: &str) -> Option<&str> {
        match key {
            "sync_on" => self.sync_on.as_deref(),
            "sync_off" => self.sync_off.as_deref(),
            "phase_sync" => self.phase_sync.as_deref(),
            "phase_address" => self.phase_address.as_deref(),
            "clamp" => self.clamp.as_deref(),
            "unclamp" => self.unclamp.as_deref(),
            "torque_skip" => self.torque_skip.as_deref(),
            "catcher" => self.catcher.as_deref(),
            _ => None,
        }
    }

    /// The script's object: each stated word by its script name, `null` when not stated.
    #[must_use]
    pub fn props(&self) -> Value {
        let mut o = Map::new();
        for (key, js) in TRANSFER_KEYS {
            o.insert(js.to_owned(), self.get(key).map_or(Value::Null, |w| json!(w)));
        }
        Value::Object(o)
    }
}

/// One control word: letters and digits, with an optional point (`M123`, `M19.1`, `R`).
pub(super) fn is_word(w: &str) -> bool {
    !w.is_empty()
        && w.len() <= 16
        && w.starts_with(|c: char| c.is_ascii_alphabetic())
        && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

/// Parse the `transfer` block of the work spindle `id`; `None` when the file states none.
///
/// # Errors
/// A block that is not an object, an unknown key, or a value that is not one control word.
pub(super) fn parse(v: Option<&Value>, id: &str) -> Result<Option<TransferCodes>, String> {
    let obj = match v {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Object(o)) => o,
        Some(x) => {
            return Err(format!("machine file: work_spindle '{id}': transfer must be an object of control words, not {x}"));
        }
    };
    let mut out = TransferCodes::default();
    for (key, val) in obj {
        let Some(slot) = out.slot(key) else {
            let known: Vec<&str> = TRANSFER_KEYS.iter().map(|(k, _)| *k).collect();
            return Err(format!(
                "machine file: work_spindle '{id}': transfer key '{key}' is not one of {}",
                known.join(", ")
            ));
        };
        match val {
            Value::Null => {}
            Value::String(w) if is_word(w.trim()) => *slot = Some(w.trim().to_owned()),
            other => {
                return Err(format!(
                    "machine file: work_spindle '{id}': transfer {key} must be one control word (such as M123), not {other}"
                ));
            }
        }
    }
    Ok(Some(out))
}
