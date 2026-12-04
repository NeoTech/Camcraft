//! The incomplete plan warning (#4715): a planner that did not plan a
//! level as asked (the path kernel's named gap, #3933) keeps its path, the
//! operation shows it, and the post is held until the user changes the
//! operation (AGENTS.md Prime Directive: "mark it incomplete").
//! A path that the kernel planned is experimental and held the same way
//! until its kind's switch (#4879, decision 4882 D3).
//!
//! Provenance: our own design record `docs/decisions/4715-incomplete-held.md`.
//! No vendor material consulted.

/// Why a level is not as asked, in a [`super::Warning::PlanIncomplete`].
/// The variant names are a file format (the cache of the project file).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncompleteCause {
    /// A stage did not plan the level as asked; its notes give the reason.
    #[default]
    NotAsAsked,
    /// The offset spiral breaks: a revolution cannot stay in the band
    /// between two rings, and the next ring is a cut of its own (#3933).
    SpiralBreak,
}

/// The text of [`super::Warning::PlanIncomplete`]: the place, the reason
/// and the Z level of the first gap, and what the user does.
pub(super) fn write_incomplete(
    f: &mut core::fmt::Formatter<'_>,
    gaps: usize,
    at_xyz: [f64; 3],
    cause: IncompleteCause,
) -> core::fmt::Result {
    let [x, y, z] = at_xyz;
    let why = match cause {
        IncompleteCause::SpiralBreak => "the offset spiral breaks",
        IncompleteCause::NotAsAsked => "a stage did not plan the level as asked",
    };
    write!(
        f,
        "incomplete: {why} at ({x:.3}, {y:.3}) at Z {z:.3} ({gaps} gap{} on that level) - the path is shown, \
         the notes give the reason; change the operation and generate it again (the post is held)",
        if gaps == 1 { "" } else { "s" }
    )
}

/// The setting that names the operation kinds the path kernel plans
/// (#4878). The same name as `camcraft_pathkernel::engine::PLANNER_ENV`;
/// the sim crate does not depend on the kernel.
pub const PLANNER_SETTING: &str = "CAMCRAFT_PLANNER";

/// The text of [`super::Warning::KernelExperimental`]: what the path is,
/// the setting that made it, and how the user posts the operation.
pub(super) fn write_experimental(f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    write!(
        f,
        "experimental: the path kernel planned this path ({PLANNER_SETTING} names this operation kind) - the path \
         is shown and can be simulated; the post is held until the kind's switch. Remove the kind from \
         {PLANNER_SETTING} and generate it again to post it from the present planner"
    )
}

#[cfg(test)]
mod tests {
    use super::super::Warning;

    #[test]
    fn a_kernel_path_is_experimental_and_holds_the_post() {
        let w = Warning::KernelExperimental { at: 3 };
        assert!(w.blocks_post(), "#4879: a kernel path is not posted");
        let text = w.to_string();
        assert!(text.starts_with("experimental: the path kernel planned this path"), "{text}");
        assert!(text.contains("CAMCRAFT_PLANNER"), "the setting by name: {text}");
    }
}
