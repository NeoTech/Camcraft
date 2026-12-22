//! The fixture laws (c2)/(d2) at generation, split out of `generate.rs`
//! verbatim (#5013 refresh, the 400-line law).

use super::*;

/// The fixture laws (c2)/(d2) at generation, exactly as the post gate
/// runs them (`posting::fixture_problems`, M13.8 owed): the steel split
/// by whether it turns with the part, the spindle housing riding posed
/// rapids too. `all` is the unsplit list - empty means no steel this op
/// could strike at all (the machine-derived table included), and the
/// spindle band is never tested on its own. A fixed box loses a hit only
/// where the machine frame proves the move clear; the turning boxes keep
/// the path-frame verdict untouched. #339: `meshes` (the tagged models'
/// closed meshes, empty for a lathe's tool) then acquit the moves
/// (upright, posed or turned) a box flagged and its real steel does not meet
/// (`verify::mesh_refined` - the mesh never adds a hit).
#[allow(clippy::too_many_arguments)] // the gate's inputs + the meshes
pub(super) fn workholding_warnings(
    path: &Toolpath,
    (geom, holder): (&crate::tools::ToolGeom, &camcraft_tools::holder_profile::HolderStack),
    all: &[crate::fixture::FixtureBox],
    (turning, fixed): &(Vec<crate::fixture::FixtureBox>, Vec<crate::fixture::FixtureBox>),
    axis: Option<verify::RotaryAxis>,
    spindle: Option<(f64, f64)>,
    meshes: &[crate::fixture::MeshedFixture],
    travel: crate::cl::RotaryTravel,
) -> Vec<Warning> {
    if all.is_empty() {
        return Vec::new();
    }
    let wh = verify::Workholding { turning, fixed, axis };
    // The post gate's own per-op law (#339 slice 5): one law, one verdict.
    let warns = crate::fixture_struck::path_hits(path, (geom, holder), &wh, spindle, meshes, travel);
    crate::fixture::log_mesh_refusals(meshes);
    warns
}
