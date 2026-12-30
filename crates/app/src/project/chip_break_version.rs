//! The conditional project file step of the Drill operation's chip-break
//! retract (#9295). Own design note: the conditional-step pattern of
//! `deep_peck_version.rs` and `proposed_stock_version.rs`.

use super::file::PROJECT_VERSION;
use super::proposed_stock_version::PROPOSED_STOCK_PROJECT_VERSION;
use super::{EntityDto, ParamsDto};

/// v115 (#9295), conditional: a Drill operation states a chip-break retract
/// (`chip_break_retract`), or a cached cycle carries the retract that made
/// its chain. An older reader ignores the unknown key: it would drop the
/// retract, show the old hop and post the control's canned cycle (a
/// different motion from the one that was verified). It must refuse the
/// file by its version instead. A file that states no retract keeps the
/// version it had. Whoever merges later renumbers.
pub const CHIP_BREAK_PROJECT_VERSION: u32 = 115;
const _: () = assert!(
    CHIP_BREAK_PROJECT_VERSION > PROPOSED_STOCK_PROJECT_VERSION,
    "the chip-break retract step of #9295 must stand above every other conditional step"
);

/// The newer of `prev` and the v115 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if CHIP_BREAK_PROJECT_VERSION > prev { CHIP_BREAK_PROJECT_VERSION } else { prev }
}

impl ParamsDto {
    /// Does the stored form need a reader that knows the chip-break
    /// retract? The one place that says so: the project file and the cut
    /// recipe library (`cut_recipe.rs`) both ask it.
    pub(crate) fn states_chip_break_retract(&self) -> bool {
        matches!(self, Self::Drill { chip_break_retract: Some(_), .. })
    }
}

/// Whether the document holds a stated retract: an operation that states
/// it, or a cached path with a cycle that carries it.
pub(super) fn holds(entities: &[EntityDto]) -> bool {
    entities.iter().filter_map(|entity| entity.operation.as_ref()).any(|op| {
        op.params.states_chip_break_retract()
            || op.cache.as_ref().is_some_and(|c| c.cycles.iter().any(|cy| cy.chip_break_retract.is_some()))
    })
}

/// The version a save writes: `below` (the version of every other step),
/// or v115 when the document holds a stated retract.
pub(super) fn written(below: u32, holds_retract: bool) -> u32 {
    if holds_retract { below.max(CHIP_BREAK_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the v115 step adds one key to the
/// current project shape, so it reads natively. Each other version passes
/// through.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == CHIP_BREAK_PROJECT_VERSION && CHIP_BREAK_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

// v115 is not the next ladder number (see `deep_peck_version.rs`).
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v115 (#9295) reads as the v88 shape: map the chip-break retract step again when PROJECT_VERSION moves"
);
