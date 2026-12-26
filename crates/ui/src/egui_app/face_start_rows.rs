//! The Face start and exit groups on Geometry (#3326, #8123).
//! Off shows the automatic corner. Switching on seeds that corner, so
//! the path stays until the user moves the point.
//! Provenance: our own page over the Face raster; no vendor material.

use egui::Ui;

use camcraft_app::geo2d::Point2;
use camcraft_app::machining2d::exit_stepover_in;
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, OpStatus};
use camcraft_app::path_picks::PathPicks;
use camcraft_app::units::Unit;

use crate::start_exit_pick::StartExitRole;
use crate::state::State;

use super::start_exit_rows::{EXIT_GROUP, START_GROUP, PickGroup, typed_group};

/// The automatic Face raster's two corners, and the footprint box they
/// sit on, so the page can name the low or high side.
pub(super) struct FaceAuto {
    pub lo: Point2,
    pub hi: Point2,
    pub start: Point2,
    pub exit: Point2,
}

/// #8124: the note of the current path that its rows stand at a smaller
/// stepover than the typed one, to reach the exit point, in the unit `u` of
/// the page. `None` while the page has an edit, of any of its fields, or the
/// path is not current: the number is of that path. The state word is not
/// asked: "Suppressed" and "Refused" hide that a path is stale.
pub(super) fn used_stepover(state: &State, u: Unit) -> Option<String> {
    let OpParams::Face { stepover, .. } = &state.op_ui.params else { return None };
    let e = model::find_by_name(&state.world, &state.op_ui.name)?;
    let note = model::with_toolpath(&state.world, &e, |t| t.path.notes.iter().find_map(|n| exit_stepover_in(n, *stepover, u)))??;
    let current = operation::status_of(&state.world, &e) == OpStatus::Ok;
    (current && !state.has_page_edits()).then_some(note)
}

fn x_side(x: f64, lo: f64, hi: f64) -> &'static str {
    if (x - lo).abs() <= (x - hi).abs() {
        "low"
    } else {
        "high"
    }
}

/// #3326: the Face's Start point and Exit point groups, typed in model
/// X and Y. Apply commits the draft through the undoable command.
pub(super) fn raster_groups(ui: &mut Ui, u: Unit, picks: &mut PathPicks, auto: Option<FaceAuto>) {
    let start = [
        "Choose the start point",
        "Start X",
        "Start Y",
        "Clear start",
    ];
    let exit = ["Choose the exit point", "Exit X", "Exit Y", "Clear exit"];
    let help = "click the part or the stock in the viewport; the raster snaps to the corner of the face nearest the click";
    let (start_seed, exit_seed, start_line, exit_line) = match auto {
        Some(a) => (
            Some(a.start),
            Some(a.exit),
            format!(
                "Automatic: the {} X, low Y corner",
                x_side(a.start.x, a.lo.x, a.hi.x)
            ),
            format!(
                "Automatic: the {} X side of the high Y edge",
                x_side(a.exit.x, a.lo.x, a.hi.x)
            ),
        ),
        None => (
            None,
            None,
            "Automatic: the low Y edge is cut first".to_owned(),
            "Automatic: the raster ends on the high Y edge".to_owned(),
        ),
    };
    typed_group(
        ui,
        u,
        START_GROUP,
        start,
        PickGroup {
            says: "the raster starts at the corner of the face nearest this point; the first row and the step direction follow from that corner",
            seed: start_seed,
            automatic: Some(&start_line),
        },
        Some((StartExitRole::Start, help)),
        &mut picks.start,
    );
    typed_group(
        ui,
        u,
        EXIT_GROUP,
        exit,
        PickGroup {
            says: "the last row ends on the side nearest this point; a side that the row count cannot reach from the start corner takes one more row at a smaller stepover, stated on Passes after Generate; a face of one row is refused by name",
            seed: exit_seed,
            automatic: Some(&exit_line),
        },
        Some((StartExitRole::Exit, help)),
        &mut picks.exit,
    );
}
