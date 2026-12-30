//! The conditional project file step of the Face pass options (#9902):
//! `one_way`, `direction_angle`, and `stepover_overrun`.
//! Own design note: the conditional-step pattern of `proposed_stock_version.rs`
//! and `deep_peck_version.rs`.

use super::file::PROJECT_VERSION;
use super::proposed_stock_version::PROPOSED_STOCK_PROJECT_VERSION;
use super::{EntityDto, ParamsDto};

/// v117 (#9902), conditional: a Face operation sets `one_way: true`, a
/// non-zero `direction_angle`, or a non-zero `stepover_overrun`. An older
/// reader accepts only the versions it knows and ignores unknown keys: it
/// would drop the option and post a different Face toolpath with no word.
/// It must refuse the file by its version instead. Files whose Face
/// operations keep all three defaults keep the version they had.
/// The number is 117: v115 is taken by open PRs #9508 and #7357; whoever
/// merges later renumbers.
pub const FACE_PASS_OPTIONS_PROJECT_VERSION: u32 = 117;
const _: () = assert!(
    FACE_PASS_OPTIONS_PROJECT_VERSION > PROPOSED_STOCK_PROJECT_VERSION,
    "the Face pass options step of #9902 must stand above every other conditional step"
);

/// The newer of `prev` and this step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if FACE_PASS_OPTIONS_PROJECT_VERSION > prev { FACE_PASS_OPTIONS_PROJECT_VERSION } else { prev }
}

/// Whether any Face operation in `entities` uses a non-default #9902 option.
pub(super) fn holds(entities: &[EntityDto]) -> bool {
    entities.iter().filter_map(|entity| entity.operation.as_ref()).any(|op| {
        matches!(
            &op.params,
            ParamsDto::Face { one_way, direction_angle, stepover_overrun, .. }
                if *one_way || *direction_angle != 0.0 || *stepover_overrun != 0.0
        )
    })
}

/// The version a save writes: `below` (the version of every other step), or
/// v117 when a Face operation uses any non-default pass option.
pub(super) fn written(below: u32, holds_options: bool) -> u32 {
    if holds_options { below.max(FACE_PASS_OPTIONS_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: v117 adds the three Face pass option
/// keys to the current project shape, so it reads natively.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == FACE_PASS_OPTIONS_PROJECT_VERSION && FACE_PASS_OPTIONS_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

// v117 is not the next ladder number either. If PROJECT_VERSION moves, a v117
// file (the v88 shape plus the keys) would read as the new version and skip
// its migrations. Stop the build so that a person maps v117 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v117 (#9902) reads as the v88 shape: map the Face pass options step again when PROJECT_VERSION moves"
);
