//! Marking first (#1447): a laser, plasma or waterjet op flagged as a
//! marking pass runs before every other op of its setup, so the marks
//! land while the sheet is still whole and flat, before any part is cut
//! free and can tip or shift.
//!
//! Provenance: general sheet-cutting practice (etch, scribe and mark
//! before the cut); the sheet phase law of
//! `camcraft_geometry::nesting::cut_order` (`CutPhase::Marking` first,
//! #2159) is the model. Our own design.
//!
//! The law is one small key, [`run_phase`], that both program walks sort
//! by right after the setup rank (`setup::operation_order` and
//! `program_entry::sequence`), so the two cannot disagree. A sheet
//! toolpath built from a nest (#2161) can call the same key.

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::operation::OpParams;

/// The phase of a marking pass: it sorts before [`CUT`].
pub const MARKING: u8 = 0;
/// The phase of every other op and of each Pause / Home entry.
pub const CUT: u8 = 1;

/// Can this kind be a marking pass? The jet kinds only: a laser, a
/// plasma torch or a waterjet marks the sheet with the same head that
/// cuts it, at lower power or pressure.
#[must_use]
pub fn is_jet(params: &OpParams) -> bool {
    matches!(params, OpParams::LaserProfile(_) | OpParams::PlasmaProfile(_) | OpParams::WaterjetProfile(_))
}

/// The run phase of a flag on an op of these params: a marking pass
/// only for a jet kind, so a flag left on another kind (after a kind
/// change) moves nothing.
#[must_use]
pub fn phase_of(marking: bool, params: &OpParams) -> u8 {
    if marking && is_jet(params) { MARKING } else { CUT }
}

/// The run phase of an entity of the program list: [`MARKING`] for a
/// jet op flagged as a marking pass, [`CUT`] for everything else.
#[must_use]
pub fn run_phase(world: &World, entity: &Entity) -> u8 {
    let marking = model::operation_meta_of(world, entity).marking;
    if !marking {
        return CUT;
    }
    model::operation_of(world, entity).map_or(CUT, |op| phase_of(marking, &op.params))
}
