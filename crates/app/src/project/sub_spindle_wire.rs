//! The conditional project file step of the sub-spindle keys (#4599).
//! Provenance: our own project grammar (`project/file.rs`).

use super::*;

/// Conditional: a setup states the work spindle it runs on (`spindle`;
/// absent is the first work spindle, what every older file ran on), or the
/// file holds a Transfer operation (`transfer`, with its optional part-off
/// cut `part_off`). An older reader must refuse the file by its version
/// rather than drop the key and post a sub-spindle setup on the main
/// spindle, or drop the hand-off between the setups. A file without these
/// keys keeps the version it would write without them.
///
/// A save writes the highest step a file holds, so this step stands above
/// every other conditional step. If it did not, a reader of the higher step
/// would open a file that holds both, and drop the spindle. It was v113 until
/// the proposed stock took v114. A new conditional step moves it up again.
pub const SUB_SPINDLE_PROJECT_VERSION: u32 = 115;
const _: () = assert!(
    SUB_SPINDLE_PROJECT_VERSION > PROJECT_VERSION
        && SUB_SPINDLE_PROJECT_VERSION > PROPOSED_STOCK_PROJECT_VERSION
        && SUB_SPINDLE_PROJECT_VERSION == NEWEST_PROJECT_VERSION,
    "the sub-spindle step of #4599 must stand above every other conditional step"
);

/// The newer of `prev` and this step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if SUB_SPINDLE_PROJECT_VERSION > prev { SUB_SPINDLE_PROJECT_VERSION } else { prev }
}

/// The version a loaded file reads as: this step adds its keys to the
/// current project shape (with the records of any other conditional step), so
/// it reads natively.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == SUB_SPINDLE_PROJECT_VERSION { PROJECT_VERSION } else { version }
}

/// The version a save writes: [`SUB_SPINDLE_PROJECT_VERSION`] when a setup
/// states its work spindle or an operation is a Transfer, else the version
/// the file would write without them (#3406's rule, then #3368's).
pub(super) fn written_version(entities: &[EntityDto]) -> u32 {
    let ordinary = super::part_in_spindle_wire::written_version(entities);
    let states_spindle = entities
        .iter()
        .filter_map(|entity| entity.setup.as_ref())
        .any(|setup| setup.spindle.is_some());
    let holds_transfer = entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .any(|op| matches!(op.params, ParamsDto::Transfer(_)));
    if states_spindle || holds_transfer {
        ordinary.max(SUB_SPINDLE_PROJECT_VERSION)
    } else {
        ordinary
    }
}
