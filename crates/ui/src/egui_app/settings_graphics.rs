//! The shading rows of the Settings window's Graphics section (#5534): the
//! two presets (Performance, Quality), the ground shadow and the ambient
//! occlusion. They left the viewport's Display menu: a user sets them once,
//! not per view. The state fields, the presets and the kept `view.json`
//! keys are the ones the menu used (#2834): only the place of the rows
//! moved. The two switches draw through the one wgpu pass that the native
//! window and the browser shell share, so no row is hidden on wasm; the two
//! wireframe modes draw neither, so the switches are disabled there.
//!
//! Provenance: our own rows, moved from our Display menu (#2834); layout
//! after the settings-page practice of issue #5534; our own wording.

use egui::Ui;

use super::layout;
use crate::display_quality::QualityPreset;
use crate::state::State;

pub(crate) const GROUND_SHADOW: &str = "Ground shadow";
pub(crate) const AMBIENT_OCCLUSION: &str = "Ambient occlusion";
pub(crate) const PRESET: &str = "Preset";

pub(crate) const NOT_IN_WIREFRAME: &str = "The wireframe modes do not draw this. Select a shaded mode.";

/// The preset radios and the two shading switches. Each change is kept at
/// once (`persist_view`), as the menu kept it.
pub(crate) fn rows(ui: &mut Ui, state: &mut State) {
    let mut kept = false;
    layout::prop_row_hint(
        ui,
        PRESET,
        "Performance draws fastest. Quality turns on the ground shadow and the ambient occlusion. One switch changed by hand leaves no preset chosen.",
        |ui| {
            let active = QualityPreset::active(state.effects());
            // The row lays out right to left, so the reversed list reads Performance first.
            for preset in QualityPreset::ALL.into_iter().rev() {
                if ui.radio(active == Some(preset), preset.label()).on_hover_text(preset.tooltip()).clicked() {
                    preset.apply(state);
                    kept = true;
                }
            }
        },
    );
    // The switches keep their values for the next shaded mode.
    let shaded = !state.display.is_wireframe();
    ui.add_enabled_ui(shaded, |ui| {
        // The reason hangs on each row, caption and box: a disabled group's
        // own response is enabled (it is the parent's), so it would never show.
        kept |= switch_row(ui, GROUND_SHADOW, &mut state.ground_shadow, "Draw a soft shadow of the model on the floor.");
        kept |= switch_row(
            ui,
            AMBIENT_OCCLUSION,
            &mut state.ambient_occlusion,
            "Make the faces of the model darker in their corners.",
        );
    });
    if kept {
        state.persist_view();
    }
}

/// One check row. `help` is the hover of the box; a disabled row says
/// `NOT_IN_WIREFRAME` on the box and on its caption. Returns whether the value changed.
fn switch_row(ui: &mut Ui, label: &str, value: &mut bool, help: &str) -> bool {
    let top = ui.cursor().min;
    let r = layout::check_row(ui, label, value).on_hover_text(help).on_disabled_hover_text(NOT_IN_WIREFRAME);
    let caption = egui::Rect::from_min_max(top, egui::pos2(r.rect.left(), r.rect.bottom()));
    if !ui.is_enabled() && caption.is_positive() {
        ui.interact(caption, r.id.with("caption-why"), egui::Sense::hover()).on_disabled_hover_text(NOT_IN_WIREFRAME);
    }
    r.changed()
}
