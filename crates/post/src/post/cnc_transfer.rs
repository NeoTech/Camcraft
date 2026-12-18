//! The hand-off numbers of the part transfer in the intermediate stream (#4599 part d).
//!
//! Provenance: our own line format (`docs/CNC-INTERMEDIATE.md`); the steps are the public pick-off
//! sequence of a sub-spindle lathe (decision 4599, section 4.3). No vendor material.
//!
//! `PART TRANSFER <from> <to>` stays the legacy line: no hand-off words, the script's comment
//! default. A Transfer operation writes the words of steps 1 to 4 after the stations:
//! `SYNC <rpm> [PHASE <deg>] PICKOFF <µm> GRIP <µm> [SEAT 1]`. After its cut (step 5) it writes
//! the record of steps 6 to 8: `PART RELEASE <from> <to> WITHDRAW <µm> [SEVER 1] [UNLOAD 1] [OPEN 1]`.
//! `OPEN 1` (a transfer with no part-off cut, a part held whole in the giving chuck): the giving
//! spindle's chuck opens before the withdraw.
//! Lengths are µm integers (the lattice law); the speed and the angle are 6-decimal reals. A
//! hand-off line that misses a word, repeats one, or carries an unknown one is refused by name.

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Steps 1 to 4 of the pick-off: what the receiving spindle does before the cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandOff {
    /// Both spindles turn at this speed while they hold the part together, rpm.
    pub sync_rpm: f64,
    /// The C phase angle between the spindles, degrees; `None` when no phase sync is asked.
    pub phase_deg: Option<f64>,
    /// The receiving spindle's MACHINE Z at the grip, mm.
    pub pickoff_z: f64,
    /// How deep the receiving chuck grips the piece, mm.
    pub grip: f64,
    /// A push-off (torque-limit) check that the piece is seated.
    pub seat_check: bool,
}

/// Steps 6 to 8 of the pick-off: what the receiving spindle does after the cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReleaseRec {
    /// The spindle that held the bar (1-based, as in `PART TRANSFER`).
    pub from: u32,
    /// The spindle that holds the piece now.
    pub to: u32,
    /// The receiving spindle's MACHINE Z after the withdraw, mm.
    pub withdraw_z: f64,
    /// A torque-limit check, before the withdraw, that the part-off cut went through.
    pub sever_check: bool,
    /// The piece goes to the part catcher after the withdraw.
    pub unload: bool,
    /// The giving spindle's chuck opens before the withdraw: a transfer with no part-off cut
    /// hands over a part that the giving chuck still holds (second review of #4600).
    pub open_from: bool,
}

/// µm-integer text, the stream's length law.
fn q(v: f64) -> String {
    if !v.is_finite() {
        return "nan".into();
    }
    ((v * 1000.0).round() as i64).to_string()
}

fn flag(on: bool, word: &str) -> String {
    if on { format!(" {word} 1") } else { String::new() }
}

impl HandOff {
    /// The words after `PART TRANSFER <from> <to>` (with a leading space).
    #[must_use]
    pub fn words(&self) -> String {
        let phase = self.phase_deg.map_or_else(String::new, |p| format!(" PHASE {p:.6}"));
        format!(
            " SYNC {:.6}{phase} PICKOFF {} GRIP {}{}",
            self.sync_rpm,
            q(self.pickoff_z),
            q(self.grip),
            flag(self.seat_check, "SEAT")
        )
    }

    /// The properties `onPartTransfer` reads, besides `From` and `To`.
    pub fn props(&self, p: &mut BTreeMap<String, Value>) {
        p.insert("SyncSpeed".into(), json!(self.sync_rpm));
        p.insert("PhaseDegrees".into(), self.phase_deg.map_or(Value::Null, |a| json!(a)));
        p.insert("PickoffZ".into(), json!(self.pickoff_z));
        p.insert("GripLength".into(), json!(self.grip));
        p.insert("SeatCheck".into(), json!(self.seat_check));
    }
}

impl ReleaseRec {
    /// The canonical line (newline-terminated).
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "PART RELEASE {} {} WITHDRAW {}{}{}{}\n",
            self.from,
            self.to,
            q(self.withdraw_z),
            flag(self.sever_check, "SEVER"),
            flag(self.unload, "UNLOAD"),
            flag(self.open_from, "OPEN")
        )
    }

    /// The properties `onPartRelease` reads.
    pub fn props(&self, p: &mut BTreeMap<String, Value>) {
        p.insert("command".into(), json!("PartRelease"));
        p.insert("From".into(), json!(self.from));
        p.insert("To".into(), json!(self.to));
        p.insert("WithdrawZ".into(), json!(self.withdraw_z));
        p.insert("SeverCheck".into(), json!(self.sever_check));
        p.insert("Unload".into(), json!(self.unload));
        p.insert("OpenFrom".into(), json!(self.open_from));
    }

    /// The trace pane's name for the record.
    #[must_use]
    pub fn label(&self) -> String {
        format!("part release {}→{} · withdraw Z {:.3}", self.from, self.to, self.withdraw_z)
    }
}

/// Key/value words, each key once and known; `what` names the line in a refusal.
fn words<'a>(it: impl Iterator<Item = &'a str>, keys: &[&str], what: &str) -> Result<BTreeMap<String, f64>, String> {
    let mut seen = BTreeMap::new();
    let mut it = it;
    while let Some(k) = it.next() {
        if !keys.contains(&k) {
            return Err(format!("{what}: unknown word {k:?}"));
        }
        let v = it.next().ok_or_else(|| format!("{what} {k} needs a value"))?;
        let n = v
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("{what} {k} {v:?} is not a number"))?;
        if seen.insert(k.to_owned(), n).is_some() {
            return Err(format!("{what} {k} given twice"));
        }
    }
    Ok(seen)
}

fn need(seen: &BTreeMap<String, f64>, k: &str, what: &str) -> Result<f64, String> {
    seen.get(k).copied().ok_or_else(|| format!("{what} needs {k}"))
}

fn flag_of(seen: &BTreeMap<String, f64>, k: &str, what: &str) -> Result<bool, String> {
    match seen.get(k).copied() {
        None => Ok(false),
        Some(v) if v.to_bits() == 0.0_f64.to_bits() => Ok(false),
        Some(v) if v.to_bits() == 1.0_f64.to_bits() => Ok(true),
        Some(v) => Err(format!("{what} {k} {v} is not 0 or 1")),
    }
}

/// The words after `PART TRANSFER <from> <to>`: `Ok(None)` when there are none (the legacy line).
///
/// # Errors
/// A missing, repeated, unknown or non-numeric word.
pub fn parse_hand_off<'a>(it: impl Iterator<Item = &'a str>) -> Result<Option<HandOff>, String> {
    const WHAT: &str = "PART TRANSFER";
    let seen = words(it, &["SYNC", "PHASE", "PICKOFF", "GRIP", "SEAT"], WHAT)?;
    if seen.is_empty() {
        return Ok(None);
    }
    Ok(Some(HandOff {
        sync_rpm: need(&seen, "SYNC", WHAT)?,
        phase_deg: seen.get("PHASE").copied(),
        pickoff_z: need(&seen, "PICKOFF", WHAT)? / 1000.0,
        grip: need(&seen, "GRIP", WHAT)? / 1000.0,
        seat_check: flag_of(&seen, "SEAT", WHAT)?,
    }))
}

/// The words after `PART RELEASE`.
///
/// # Errors
/// A station that is not a 1-based number, or a missing, repeated, unknown or non-numeric word.
pub fn parse_release<'a>(mut it: impl Iterator<Item = &'a str>) -> Result<ReleaseRec, String> {
    const WHAT: &str = "PART RELEASE";
    let mut station = |which: &str| {
        let w = it.next().ok_or_else(|| format!("{WHAT} needs its {which} station"))?;
        w.parse::<u32>()
            .ok()
            .filter(|n| *n >= 1)
            .ok_or_else(|| format!("{WHAT} station {w:?} is not a 1-based spindle number"))
    };
    let from = station("FROM")?;
    let to = station("TO")?;
    let seen = words(it, &["WITHDRAW", "SEVER", "UNLOAD", "OPEN"], WHAT)?;
    Ok(ReleaseRec {
        from,
        to,
        withdraw_z: need(&seen, "WITHDRAW", WHAT)? / 1000.0,
        sever_check: flag_of(&seen, "SEVER", WHAT)?,
        unload: flag_of(&seen, "UNLOAD", WHAT)?,
        open_from: flag_of(&seen, "OPEN", WHAT)?,
    })
}
