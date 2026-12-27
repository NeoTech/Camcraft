//! The part transfer of a Transfer operation at the engine (#4599 part d).
//!
//! A `PART TRANSFER` line with hand-off words, or a `PART RELEASE` line, is a real hand-off: the
//! receiving spindle syncs, moves, grips and withdraws. The prelude's `onPartTransfer` writes a
//! comment, which is correct for the legacy line (a bar-fed part-off that only names the two
//! stations) but never for a hand-off: a transfer is never posted as a comment (decision 4599,
//! 4.6). So a program with a hand-off is refused by name, before any hook runs, when the script
//! keeps the prelude's `onPartTransfer` or does not define `onPartRelease`.
//!
//! Provenance: this engine's manifest-and-hook refusal pattern (`manual_change.rs`, the
//! `onRadiusCompensation` law). No vendor material.

use super::cnc::Record;
use super::js::{Script, is_true};
use super::PostError;

/// The marker the prelude sets on its own `onPartTransfer`. A script that defines the hook
/// replaces the function, and the marker goes with it.
pub const DEFAULT_MARK: &str = "_camcraftDefault";

/// The first operation of the stream that hands a part over, or `None` when no record is a
/// hand-off (a legacy `PART TRANSFER` line is not).
fn hand_off_op(records: &[Record]) -> Option<String> {
    let mut op = String::new();
    for r in records {
        match r {
            Record::Param { name, value } if name == "OperationName" => {
                op = value.as_str().unwrap_or("").to_owned();
            }
            Record::Transfer { hand: Some(_), .. } | Record::Release(_) => return Some(op),
            _ => {}
        }
    }
    None
}

/// The refusal for a script that cannot write a hand-off the stream asks for, or `None`.
///
/// # Errors
/// A script evaluation failure.
pub fn refusal(s: &mut Script, records: &[Record]) -> Result<Option<String>, PostError> {
    let Some(op) = hand_off_op(records) else {
        return Ok(None);
    };
    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
    let post = super::units::post_name(s)?;
    let default = is_true(&s.eval_src(&format!(
        "typeof onPartTransfer !== \"function\" || onPartTransfer.{DEFAULT_MARK} === true"
    ))?);
    if default {
        return Ok(Some(format!(
            "{who}the program hands the part to another work spindle, but {post} does not define onPartTransfer - \
             a transfer is never posted as a comment; use a post that writes the hand-off (the Fanuc lathe post does)"
        )));
    }
    if !s.hook_exists("onPartRelease") {
        return Ok(Some(format!(
            "{who}the program hands the part to another work spindle, but {post} does not define onPartRelease - \
             it cannot write the withdraw after the part-off cut; use a post that writes the hand-off"
        )));
    }
    Ok(None)
}
