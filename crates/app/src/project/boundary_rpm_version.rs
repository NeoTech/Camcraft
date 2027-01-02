//! The conditional project file step of the 3D Finish boundary pass's own
//! spindle speed (#6684). Own design note: the conditional-step pattern of
//! `op_spindle_version.rs` and `max_chip_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::file::AIR_ONLY_PROJECT_VERSION;
use super::skipped_hatch_version::SKIPPED_HATCH_PROJECT_VERSION;

/// v120 (#6684), conditional: a 3D Finish states its boundary pass's own
/// rpm (`boundary_rpm`). An older reader ignores the unknown key, and the
/// cached `spindle` changes with it: after Generate it would post the pass
/// at the operation's speed (a wrong S word) without a word. It must refuse
/// the file by its version instead, as the operation speed override does
/// (v101). Files without the key keep the version they had. A v120 file has
/// the current PROJECT_VERSION shape plus the key, and may also hold the
/// earlier conditional records. The number is 120: v119 is #6481's air-only
/// step (on main), v117 is taken by open PRs (#10248, #10422). Whoever
/// merges later renumbers.
pub const BOUNDARY_RPM_PROJECT_VERSION: u32 = 120;
const _: () = assert!(
    BOUNDARY_RPM_PROJECT_VERSION > SKIPPED_HATCH_PROJECT_VERSION && BOUNDARY_RPM_PROJECT_VERSION > AIR_ONLY_PROJECT_VERSION,
    "the step of the boundary pass rpm must stand above every other conditional step"
);

/// The newer of `prev` and this step: the last link of `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if BOUNDARY_RPM_PROJECT_VERSION > prev { BOUNDARY_RPM_PROJECT_VERSION } else { prev }
}

/// The version a loaded file reads as: the step adds `boundary_rpm` to the
/// current project shape, so it reads natively.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == BOUNDARY_RPM_PROJECT_VERSION && BOUNDARY_RPM_PROJECT_VERSION > PROJECT_VERSION { PROJECT_VERSION } else { version }
}

// This is not the next ladder number (see `max_chip_load_version.rs`).
const _: () = assert!(
    PROJECT_VERSION == 88,
    "the step of the boundary pass rpm reads as the v88 shape: map it again when PROJECT_VERSION moves"
);
