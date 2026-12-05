//! The viewport's Display menu (#2818): the toolbar's Display button opens
//! it above the ribbon. Three groups: the display mode (one choice), Look
//! at, and the view switches (what the view shows, and the projection).
//! Each entry is view state: a direct field write, never a command. The
//! display mode and the grid switch are kept preferences (`state_view`).
//! #4493: the overlay line width and the anti-aliasing (#2958) moved to
//! the Settings window (`settings_window.rs`), and the group that held
//! them here is now "View options".
//!
//! Each setting here draws through the one wgpu pass that the native window
//! and the browser shell share (`view_pass`), so no entry is hidden on wasm.
//! That holds for the ground shadow and the ambient occlusion too (#2834):
//! they are vertex buffers and alpha blending, with no texture (`shade_pass`).
//! The two wireframe modes draw neither, so the two switches are disabled
//! there and say so.
//!
//! Provenance: our own menu, written from the group list of issue #2818 and
//! published CAD viewport practice; our own wording. No vendor material.

use crate::display_quality::QualityPreset;
use crate::state::{DisplayMode, State};
use crate::viewport::ProjectionMode;

/// The group titles and the entry labels: the tests read the same words.
pub(crate) const GROUP_MODE: &str = "Display mode";
pub(crate) const GROUP_LOOK_AT: &str = "Look at";
pub(crate) const GROUP_VIEW: &str = "View options";
/// The groups of the buttons that the pill does not hold (#5497): the pill's
/// own buttons on a compact pill, and the tools always.
pub(crate) const GROUP_PILL: &str = "View buttons";
pub(crate) const GROUP_TOOLS: &str = "Tools";
pub(crate) const LOOK_AT_FACE: &str = "Look at a face";
pub(crate) const SHOW_GRID: &str = "Grid";
pub(crate) const SHOW_AXES: &str = "Origin axes";
pub(crate) const PERSPECTIVE: &str = "Perspective view";
pub(crate) const ORTHOGRAPHIC: &str = "Orthographic view";
pub(crate) const LOOK_AT_PLANE: &str = "Look at a work plane";
pub(crate) const GROUND_SHADOW: &str = "Ground shadow";
pub(crate) const AMBIENT_OCCLUSION: &str = "Ambient occlusion";
/// #5176: the Measure entry (beside "Look at a face").
pub(crate) const MEASURE: &str = "Measure features";

#[path = "measure_panel.rs"]
pub(crate) mod measure_panel;

/// The id of the display-mode drop-down, and its least width.
pub(crate) const MODE_DROPDOWN: &str = "viewport-display-mode";
const MODE_W: f32 = 180.0;

/// The gap between the menu and the button that opened it.
const GAP: f32 = 8.0;

/// Draw the menu while it is open. `button` is the Display button's rect:
/// the menu stands above it, and a press on the button is the button's own
/// (it closes the menu there), not a "click elsewhere".
pub(crate) fn draw(ui: &egui::Ui, state: &mut State, button: egui::Rect, pane: egui::Rect) {
    // #5176: the Measure readout floats over the view while the tool is armed.
    measure_panel::draw(ui, state, pane);
    let compact = super::viewport_bar::is_compact(pane);
    if !state.display_menu_open {
        return;
    }
    // #4491: the menu never grows past the room above the button. On a
    // low window (1280 x 720 under the menu bar) the rows scroll, so the
    // pane's clamp never pushes the menu down over the Display button.
    let frame = egui::Frame::popup(ui.style());
    let chrome = frame.total_margin().sum().y;
    let room = max_rows_height(button, pane, chrome);
    // A click in the mode drop-down's list is not a click away from the menu.
    let popup_before = egui::Popup::is_any_open(ui.ctx());
    let area = egui::Area::new(egui::Id::unique("viewport-display-menu"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(egui::pos2(button.center().x, button.min.y - GAP))
        .constrain_to(pane)
        .show(ui.ctx(), |ui| {
            frame.show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(room).show(ui, |ui| entries(ui, state, compact));
            });
        });
    let on_button = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| button.contains(p));
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let popup = popup_before || egui::Popup::is_any_open(ui.ctx());
    if escape || (area.response.clicked_elsewhere() && !on_button && !popup) {
        state.display_menu_open = false;
    }
}

/// The height that the menu's rows can use: the pane's room above the
/// button, less the gap and the frame (`chrome`). Never below one row.
fn max_rows_height(button: egui::Rect, pane: egui::Rect, chrome: f32) -> f32 {
    (button.min.y - GAP - pane.min.y - chrome).max(MIN_ROWS)
}

/// The least height of the rows: about one row.
const MIN_ROWS: f32 = 24.0;

/// The groups, Tools first. Radios and check boxes carry the check mark of the
/// active entry and its AccessKit checked state.
fn entries(ui: &mut egui::Ui, state: &mut State, compact: bool) {
    // The part-moving tools come first (#5497): Move and Rotate are one
    // open menu away, without a scroll on a low window.
    ui.strong(GROUP_TOOLS);
    nav_rows(ui, state, &super::viewport_bar::MENU_TOOLS);
    ui.separator();
    if compact {
        ui.strong(GROUP_PILL);
        nav_rows(ui, state, &super::viewport_bar::PILL_NAVS[1..]);
        ui.separator();
    }
    ui.strong(GROUP_MODE);
    // One drop-down instead of five radio rows: the menu keeps its height
    // for the Tools group at 1366 x 768. Same state field, same modes.
    let names: Vec<&str> = DisplayMode::ALL.iter().map(|m| m.label()).collect();
    let mut pick = DisplayMode::ALL.iter().position(|m| *m == state.display).unwrap_or(0);
    let before = pick;
    let width = ui.available_width().max(MODE_W);
    super::layout::kit_dropdown(ui, MODE_DROPDOWN, &mut pick, &names, width).on_hover_text(state.display.tooltip());
    let mut kept = false;
    if let Some(&mode) = DisplayMode::ALL.get(pick).filter(|_| pick != before) {
        state.display = mode;
        kept = true;
    }
    ui.separator();
    ui.strong(GROUP_LOOK_AT);
    // #5176: Measure, a click-in-the-view tool too, shares this row: a new
    // row would make the menu scroll on the smallest screen (1366 x 768).
    let armed = crate::measure_pick::collecting(state);
    let (look, measure) = ui
        .horizontal(|ui| {
            let look = ui
                .selectable_label(state.look_at_armed, LOOK_AT_FACE)
                .on_hover_text("Click a face in the view. The view turns to face it.");
            let measure = ui.selectable_label(armed, MEASURE).on_hover_text(
                "Click faces, edges and points in the view and read their sizes and the distance between two. Changes nothing.",
            );
            (look, measure)
        })
        .inner;
    if look.clicked() {
        crate::look_at::arm(state, !state.look_at_armed);
        // The next click belongs to the view, so the menu moves away.
        state.display_menu_open = !state.look_at_armed;
    }
    let plane = ui
        .selectable_label(state.look_at_plane_armed, LOOK_AT_PLANE)
        .on_hover_text("Click an axis of an origin in the view. The view turns to face the plane of that axis. A click on Z gives the XY work plane.");
    if plane.clicked() {
        crate::look_at_plane::arm(state, !state.look_at_plane_armed);
        state.display_menu_open = !state.look_at_plane_armed;
    }
    if measure.clicked() {
        if armed {
            crate::measure_pick::disarm(state);
        } else {
            crate::measure_pick::arm(state);
        }
        state.display_menu_open = !crate::measure_pick::collecting(state);
    }
    ui.separator();
    ui.strong(GROUP_VIEW);
    kept |= ui
        .checkbox(&mut state.show_grid, SHOW_GRID)
        .on_hover_text("Show the ground grid below the model. The origin axes do not change it.")
        .changed();
    ui.checkbox(&mut state.show_world_axes, SHOW_AXES)
        .on_hover_text("Show the axes of the world origin. The ground grid stays as it is.");
    ui.radio_value(&mut state.cam.projection, ProjectionMode::Perspective, PERSPECTIVE)
        .on_hover_text("Far objects look smaller, as the eye sees them.");
    ui.radio_value(&mut state.cam.projection, ProjectionMode::Orthographic, ORTHOGRAPHIC)
        .on_hover_text("Parallel edges stay parallel. Sizes do not change with distance.");
    ui.separator();
    kept |= quality(ui, state);
    if kept {
        state.persist_view();
    }
}

/// The quality rows of the View options group (#2834): the two presets (one
/// choice, or none after a switch changed by hand) and the two shading
/// switches. True when a kept value changed.
fn quality(ui: &mut egui::Ui, state: &mut State) -> bool {
    let mut kept = false;
    let active = QualityPreset::active(state.effects());
    for preset in QualityPreset::ALL {
        if ui.radio(active == Some(preset), preset.label()).on_hover_text(preset.tooltip()).clicked() {
            preset.apply(state);
            kept = true;
        }
    }
    // The two wireframe modes draw no lit face and no shadow of one. The
    // switches keep their values for the next shaded mode.
    let shaded = !state.display.is_wireframe();
    const NOT_IN_WIREFRAME: &str = "The wireframe modes do not draw this. Select a shaded mode.";
    kept |= ui
        .add_enabled(shaded, egui::Checkbox::new(&mut state.ground_shadow, GROUND_SHADOW))
        .on_hover_text("Draw a soft shadow of the model on the floor.")
        .on_disabled_hover_text(NOT_IN_WIREFRAME)
        .changed();
    kept |= ui
        .add_enabled(shaded, egui::Checkbox::new(&mut state.ambient_occlusion, AMBIENT_OCCLUSION))
        .on_hover_text("Make the faces of the model darker in their corners.")
        .on_disabled_hover_text(NOT_IN_WIREFRAME)
        .changed();
    kept
}

/// One row for each button kind: the button's own accessible name, its
/// lit state as the check, and its own `act` (#5497). The pill's buttons and
/// the rows share one effect.
fn nav_rows(ui: &mut egui::Ui, state: &mut State, kinds: &[super::viewport_bar::Nav]) {
    use super::viewport_bar::{act, is_active, label, tooltip};
    for &kind in kinds {
        let tip = tooltip(kind, state);
        if ui.selectable_label(is_active(state, kind), label(kind)).on_hover_text(tip).clicked() {
            act(state, kind);
            // The Move / Rotate controls stand above the pill, where the open
            // menu would cover them: the menu closes after these two rows.
            if matches!(kind, super::viewport_bar::Nav::Move | super::viewport_bar::Nav::Rotate) {
                state.display_menu_open = false;
            }
        }
    }
}
