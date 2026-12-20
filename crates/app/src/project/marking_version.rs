//! The conditional project file step of a jet op's marking pass (#1447).
//! Own design note: the conditional-step pattern of
//! `max_chip_load_version.rs`.

use super::max_chip_load_version::MAX_CHIP_LOAD_PROJECT_VERSION;
use super::*;

/// v104 (#1447), conditional: an operation states `marking` (a jet op's
/// marking pass, run before every cut of its setup). An older reader
/// accepts v103 and below and ignores the unknown key: it would drop the
/// flag and post the cuts before the marks, on a sheet whose parts may
/// already have shifted. It must refuse the file by its version instead.
/// Files without a marking pass keep the version they had. A v104 file
/// has the current PROJECT_VERSION shape plus the key, and may also hold
/// the records of every earlier conditional step. The step stands above
/// v103 (#6137), so each reader of an earlier step refuses it.
pub const MARKING_PROJECT_VERSION: u32 = 104;
const _: () = assert!(
    MARKING_PROJECT_VERSION > MAX_CHIP_LOAD_PROJECT_VERSION,
    "the marking pass step of #1447 must stand above every other conditional step"
);

/// The newer of `prev` and the v104 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if MARKING_PROJECT_VERSION > prev { MARKING_PROJECT_VERSION } else { prev }
}

/// Whether any operation of the file states a marking pass.
pub(super) fn holds_marking(entities: &[EntityDto]) -> bool {
    entities.iter().filter_map(|entity| entity.operation.as_ref()).any(|op| op.marking)
}

/// The version a save writes: `below` (the version of every other step),
/// or v104 when an operation states a marking pass.
pub(super) fn written(below: u32, holds_marking: bool) -> u32 {
    if holds_marking { below.max(MARKING_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the v104 step adds `marking` to
/// the current project shape, so it reads natively. Each other version
/// passes through.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == MARKING_PROJECT_VERSION && MARKING_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

/// A marking pass on a kind that cannot mark is refused by name: this
/// build never writes one (`wire.rs` saves the flag on a jet op only).
pub(super) fn check(name: &str, op: &OperationDto) -> Result<(), ProjectError> {
    let jet = matches!(op.params, ParamsDto::LaserProfile(_) | ParamsDto::PlasmaProfile(_) | ParamsDto::WaterjetProfile(_));
    if op.marking && !jet {
        return Err(corrupt(format!(
            "'{name}' states a marking pass, but only a laser, plasma or waterjet profile can be one"
        )));
    }
    Ok(())
}

// v104 is not the next ladder number. If PROJECT_VERSION moves, a v104 file
// (the v88 shape plus the key) would read as the new version and skip its
// migrations. Stop the build so that a person maps v104 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v104 (#1447) reads as the v88 shape: map the marking pass step again when PROJECT_VERSION moves"
);
