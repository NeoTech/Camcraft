//! The 3D Finish boundary pass rows (#5591): the on/off box and the
//! pass's own feed, on the Feeds tab beside the operation's feeds. They
//! edit the page draft; Apply sends the undoable `EditOperationParams`.
//! Split out of `mill3d_page.rs` (the 400-line law).
//!
//! Provenance: our own page code over the operation parameter model; no
//! vendor material consulted.

use camcraft_app::finishing3d::FinishPattern;

use super::fields::*;

/// The box's label.
pub(crate) const BOUNDARY_PASS_LABEL: &str = "Boundary pass first";

/// What the box does: the row's hint.
const BOUNDARY_PASS_HINT: &str = "one pass around the edge of the raster before its lines, so the first line cuts only its stepover. Turn it on when the roughing left material at the edge";

/// Why the box does nothing on another pattern: the consequence line.
pub(crate) const BOUNDARY_PASS_PARALLEL_ONLY: &str =
    "The boundary pass runs on the Parallel pattern only: with this pattern the operation is refused";

/// The boundary pass rows for one 3D Finish draft.
pub(super) fn rows(
    ui: &mut Ui,
    u: Unit,
    pattern: FinishPattern,
    boundary_pass: &mut bool,
    boundary_feed: &mut Option<f64>,
    feed: f64,
) {
    check_row(ui, BOUNDARY_PASS_LABEL, boundary_pass);
    hint(ui, BOUNDARY_PASS_HINT);
    if !*boundary_pass {
        return;
    }
    if pattern != FinishPattern::Parallel {
        consequence(ui, BOUNDARY_PASS_PARALLEL_ONLY);
    }
    auto_opt(ui, "Boundary feed", "Auto", boundary_feed, "the operation's feed", feed, |ui, f| num_feed(ui, u, f));
    hint(ui, "the feed of the boundary pass's cutting moves. Auto: the operation's feed");
}
