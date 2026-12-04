//! The rule of the entry and exit of a trace (#4236): the chain region of
//! a trace has no known room beside its curve, so its entry is in air
//! above the material top, a ramp along the curve, or an asked plunge,
//! and its exit is a straight retract. Each entry and each exit of a chain
//! region passes this one guard on its whole output.
//! Provenance: our own design record (`RECOMMENDED.md`, `## #4024`)
//! "Stage 6: Entry and exit" and `docs/decisions/4236-chain-region-stages.md`.

use super::proof::Entry;
use super::room::Ctx;
use super::EntryKind;
use crate::Point2;
use crate::region::KernelRegion;
use crate::verdict::Refusal;

/// The reason why the stage does not fly a try on the chain region of a
/// trace: a kind other than air, ramp or plunge, a lead in the plane, or a
/// move off the curve of the cut.
pub const TRACE_ENTRY_MOVE: &str = "a trace enters only in air above the material top, by a ramp along its curve or by an asked plunge: no lead in the plane and no move off the curve is proved for a trace";
/// The fallback reason of the exit of a trace: no lead-out arc.
pub const TRACE_STRAIGHT_UP: &str = "a trace exits straight up: no lead-out beside its curve is proved for a trace";

/// True when `e` is a move that a trace may fly, or when `r` is not the
/// chain region of a trace. A trace may fly an air, ramp or plunge entry
/// with no lead, whose approach and descent stay on the curve of the cut
/// (the legal room of `ctx`). A geometry error is a refusal.
pub(super) fn allowed(r: &KernelRegion, ctx: &Ctx<'_>, e: &Entry) -> Result<bool, Refusal> {
    if r.chains().is_none() {
        return Ok(true);
    }
    if !matches!(e.kind(), EntryKind::Air | EntryKind::Ramp | EntryKind::Plunge) || e.lead().is_some() {
        return Ok(false);
    }
    let path: Vec<Point2> = e.approach().iter().chain(e.descent()).map(|q| q.at()).collect();
    if path.len() < 2 {
        return Ok(path.iter().all(|q| ctx.legal.contains(*q)));
    }
    ctx.holds(&path)
}
