//! The part-off cut that a Transfer operation owns (#4599 part b3), against the rest of the
//! program: a transfer with a cut generates, stamps, resolves its heights and posts its motion
//! as the Part operation with the same cut numbers and every signal off. This module builds
//! that Part and refuses a bad cut number by name, with the transfer's name.
//!
//! The transfer does not copy the Part law. Each seam (the generation job, the stamp, the
//! heights, the posted blade corner) asks [`cutting`] for the parameters that cut, and runs its
//! own Part arm on them.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md 4.3, revision 3) over the
//! Part operation's own law (M5.2 C).

use std::borrow::Cow;

use super::{GenStamp, OpParams, TransferOp};
use crate::machining2d::GenError;
use crate::schema::Operation;

/// The Part parameters that a Transfer with a cut generates as; `None` for a transfer without a
/// cut and for every other kind.
#[must_use]
pub fn cut_params(params: &OpParams) -> Option<OpParams> {
    match params {
        OpParams::Transfer(t) => t.part_params(),
        _ => None,
    }
}

/// The parameters that cut: the owned cut's Part parameters for a Transfer with a cut, else the
/// parameters themselves.
#[must_use]
pub fn cutting(params: &OpParams) -> Cow<'_, OpParams> {
    cut_params(params).map_or(Cow::Borrowed(params), Cow::Owned)
}

/// A number of the cut that must be finite and above 0.
fn positive(name: &str, what: &str, v: f64, out: &mut Vec<String>) {
    if !(v.is_finite() && v > 0.0) {
        out.push(format!("{name}: the transfer's part-off cut: the {what} {v} must be a finite number above 0"));
    }
}

/// Every reason the cut of the transfer `name` cannot be cut, by field: the same rules the Part
/// operation's door applies (`OpParams::is_sane` on the built Part parameters is the backstop
/// for a rule this list does not name). Empty for a transfer without a cut.
#[must_use]
pub fn problems(name: &str, t: &TransferOp) -> Vec<String> {
    let (Some(cut), Some(part)) = (t.part_off.as_ref(), t.part_params()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    positive(name, "tolerance", cut.tolerance, &mut out);
    positive(name, "stepdown", cut.stepdown, &mut out);
    positive(name, "feed", cut.feed, &mut out);
    positive(name, "plunge feed", cut.plunge_feed, &mut out);
    for (what, h) in [("Clearance Z", cut.clearance_z), ("Top of Part Z", cut.top_z), ("Parting Plane Z", cut.bottom_z)] {
        if !h.is_sane() {
            out.push(format!("{name}: the transfer's part-off cut: the {what} offset {} must be a finite number", h.offset));
        }
    }
    if let Some(why) = cut.kerf.problem() {
        out.push(format!("{name}: the transfer's part-off cut: {why}"));
    }
    if out.is_empty() && !part.is_sane() {
        out.push(format!("{name}: the transfer's part-off cut is not usable for a Part operation"));
    }
    out
}

/// The command door for the cut (`CreateOperation`, `PasteOperation`, `EditOperationParams`),
/// before the shared `is_sane` door, so the refusal names the field: the first of
/// [`problems`]. A retype seeds a transfer without a cut, so it has nothing to check here.
///
/// # Errors
/// The first problem of the cut, by name.
pub fn door(name: &str, params: &OpParams) -> Result<(), String> {
    let OpParams::Transfer(t) = params else {
        return Ok(());
    };
    problems(name, t).into_iter().next().map_or(Ok(()), Err)
}

/// The operation that a generation of `op` runs: for a Transfer with a cut, the same operation
/// with the cut's Part parameters (so the Part law and its verdicts run unchanged); `None` for
/// every other operation.
///
/// # Errors
/// A bad cut number, by name (the door refuses it first; a file or an old cache can still hold it).
pub fn cutting_op(op: &Operation, name: &str) -> Result<Option<Operation>, GenError> {
    let OpParams::Transfer(t) = &op.params else {
        return Ok(None);
    };
    if let Some(why) = problems(name, t).into_iter().next() {
        return Err(GenError::Invalid(why));
    }
    Ok(t.part_params().map(|params| Operation { params, ..op.clone() }))
}

/// The stamp of a Transfer with a cut: the stamp of its Part (every input the cut reads) mixed
/// with the transfer's own fields, so an edit of either marks the path stale.
#[must_use]
pub fn stamp_over(t: &TransferOp, part: GenStamp) -> GenStamp {
    use std::hash::Hasher;
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"transfer-part-off-4599-b3");
    h.write_u64(part.0);
    super::transfer::stamp(t, &mut h);
    GenStamp(h.finish())
}
