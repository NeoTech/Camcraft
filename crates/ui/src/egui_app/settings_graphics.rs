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

use camcraft_app::view::{Antialias, LineWidth};
use egui::Ui;

use super::layout;
use super::settings_rows::block;
#[cfg(not(target_arch = "wasm32"))]
use super::gpu_memory;
use solidcraft_ui_kit::{Segments, checkbox, segmented as segments_kit};
#[cfg(not(target_arch = "wasm32"))]
use solidcraft_ui_kit::{Button, button};
use super::settings_window::{
    ADAPTER, ANTIALIAS, BACKEND, LINE_WIDTH, SAMPLES, antialias_refusal, device_of, samples_line,
};
use crate::display_quality::QualityPreset;
use crate::state::State;

pub(crate) const GROUND_SHADOW: &str = "Ground shadow";
pub(crate) const AMBIENT_OCCLUSION: &str = "Ambient occlusion";
pub(crate) const PRESET: &str = "Preset";

/// The line width segments, as `line_label` words them (a test pins it).
pub(crate) const LINE_NAMES: [&str; 4] = ["1 pt", "1.5 pt", "2 pt", "3 pt"];

pub(crate) const NOT_IN_WIREFRAME: &str = "The wireframe modes do not draw this. Select a shaded mode.";

/// #2958: the overlay line width and the anti-aliasing. Each pick goes
/// through its `State` method (which also refuses an unoffered count).
/// #5957: the choices are the kit's segments on the kit's block.
pub(crate) fn page(ui: &mut Ui, state: &mut State) {
    let help = "The width of toolpaths, height planes, outlines and axes.";
    let mut at = LineWidth::ALL.iter().position(|&w| w == state.line_width).unwrap_or(usize::MAX);
    let before = at;
    if block(ui, LINE_WIDTH, Some(help), |ui| segments(ui, &mut at, &LINE_NAMES, Segments::default()))
        && at != before
        && let Some(&w) = LineWidth::ALL.get(at)
    {
        state.select_line_width(w);
    }
    let help = "Smooths the edges of models and stock. 4x uses the most graphics memory.";
    let words = Antialias::ALL.map(|a| a.word());
    let why = Antialias::ALL.map(|a| antialias_refusal(state, a));
    let why_ref = why.each_ref().map(Option::as_deref);
    let enabled = why.each_ref().map(Option::is_none);
    let mut at = Antialias::ALL.iter().position(|&a| a == state.antialias).unwrap_or(usize::MAX);
    let before = at;
    let config = Segments { enabled: &enabled, disabled_reasons: &why_ref, ..Segments::default() };
    if block(ui, ANTIALIAS, Some(help), |ui| segments(ui, &mut at, &words, config))
        && at != before
        && let Some(&a) = Antialias::ALL.get(at)
    {
        state.select_antialias(a);
    }
    rows(ui, state);
    super::settings_moved::origin_names_row(ui, state);
}

/// Restore page defaults on Graphics: a 1.5 pt line width and 4x
/// anti-aliasing (or the highest offered count), the origin names shown,
/// and the Performance preset (ground shadow and ambient occlusion off).
pub(crate) fn defaults(state: &mut State) {
    if QualityPreset::active(state.effects()) != Some(QualityPreset::Performance) {
        QualityPreset::Performance.apply(state);
        state.persist_view();
    }
    if !state.show_gizmo_names {
        state.set_gizmo_names(true);
    }
    if state.line_width != LineWidth::default() {
        state.select_line_width(LineWidth::default());
    }
    let default = Antialias::default();
    let reset_antialias = if state.samples_offered.contains(&default.samples()) {
        Some(default)
    } else {
        Antialias::ALL
            .into_iter()
            .filter(|a| state.samples_offered.contains(&a.samples()))
            .max_by_key(|a| a.samples())
    };
    if let Some(next) = reset_antialias.filter(|&a| a != state.antialias) {
        state.select_antialias(next);
    }
}

/// The label of the backend choice (#8396).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const GRAPHICS_SYSTEM: &str = "Graphics system";
/// The row of the backends that lost the device, and its button (#8396).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const LOST_SYSTEMS: &str = "Lost the device";
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const TRY_AGAIN: &str = "Try again";

/// The choices of this computer: the stored value and its words. The empty
/// value is automatic.
#[cfg(not(target_arch = "wasm32"))]
fn systems(os: &str) -> &'static [(&'static str, &'static str)] {
    match os {
        "windows" => &[("", "Automatic"), ("dx12", "Direct3D 12"), ("vulkan", "Vulkan"), ("gl", "OpenGL")],
        "macos" => &[("", "Automatic"), ("metal", "Metal")],
        _ => &[("", "Automatic"), ("vulkan", "Vulkan"), ("gl", "OpenGL")],
    }
}

/// Keep the backend choice; `""` is automatic.
#[cfg(not(target_arch = "wasm32"))]
fn set_system(state: &mut State, id: &str) {
    let next = (!id.is_empty()).then(|| id.to_owned());
    if next != state.session_prefs.gpu_backend {
        state.session_prefs.gpu_backend = next;
        state.persist_prefs();
    }
}

/// Restore page defaults: the automatic choice.
pub(crate) fn device_defaults(state: &mut State) {
    #[cfg(not(target_arch = "wasm32"))]
    set_system(state, "");
    #[cfg(target_arch = "wasm32")]
    let _ = state;
}

/// The choice of the next start, and the way out of the memory of a lost
/// device. A browser chooses its own system, so it draws neither.
#[cfg(not(target_arch = "wasm32"))]
fn system_rows(ui: &mut Ui, state: &mut State) {
    let stored = state.session_prefs.gpu_backend.as_deref().unwrap_or("");
    let choices = systems(std::env::consts::OS);
    let current = choices.iter().map(|c| c.0).find(|&id| id == stored).unwrap_or("");
    let mut pick = current;
    let help = "The graphics system that CamCraft asks for when it starts.";
    block(ui, GRAPHICS_SYSTEM, Some(help), |ui| {
        let rows: Vec<(&'static str, String, Option<&str>)> =
            choices.iter().map(|&(id, words)| (id, words.to_owned(), None)).collect();
        let r = layout::kit_choice(ui, "settings-graphics-system", &mut pick, &rows, 220.0);
        layout::name_by_row(ui, r);
    });
    if pick != current {
        set_system(state, pick);
    }
    let Some(file) = state.prefs_store.as_deref().map(gpu_memory::beside) else { return };
    let lost = gpu_memory::load(&file);
    if lost.is_empty() {
        return;
    }
    let names: Vec<&str> = lost.iter().map(|&b| crate::egui_app::gpu::backend_name(b)).collect();
    let help = "These systems are tried last, because the graphics device was lost with them.";
    let again = block(ui, LOST_SYSTEMS, Some(help), |ui| {
        ui.label(names.join(", "));
        button(ui, TRY_AGAIN, Button::Small).clicked()
    });
    if again {
        gpu_memory::forget(&file);
    }
}

/// The graphics device the viewport runs on (read-only), and the system
/// that the next start asks for.
pub(crate) fn device(ui: &mut Ui, state: &mut State) {
    let (adapter, backend) = device_of(state.gpu_line.as_deref())
        .unwrap_or_else(|| ("Not known".to_owned(), "Not known".to_owned()));
    block(ui, ADAPTER, None, |ui| named(ADAPTER, ui, &adapter));
    block(ui, BACKEND, None, |ui| named(BACKEND, ui, &backend));
    let help = "The anti-aliasing sample counts that this device offers.";
    block(ui, SAMPLES, Some(help), |ui| named(SAMPLES, ui, &samples_line(&state.samples_offered)));
    #[cfg(not(target_arch = "wasm32"))]
    system_rows(ui, state);
    layout::hint(ui, "The device is chosen when CamCraft starts: a change counts at the next start.");
}

/// A read-only value, named by its row for the accessibility tree.
fn named(label: &str, ui: &mut Ui, value: &str) {
    solidcraft_ui_kit::named_control(ui, label, |ui| solidcraft_ui_kit::value_row(ui, "", value));
}

/// The preset segments and the two shading switches. Each change is kept
/// as the menu kept it (`persist_view`; held while the window is open).
pub(crate) fn rows(ui: &mut Ui, state: &mut State) {
    let mut kept = false;
    let help = "Performance draws fastest. Quality turns on the ground shadow and the ambient occlusion. A large model can draw more slowly with Quality. One switch changed by hand leaves no preset chosen.";
    let names = QualityPreset::ALL.map(|p| p.label());
    let active = QualityPreset::active(state.effects());
    let mut at = QualityPreset::ALL.iter().position(|&p| Some(p) == active).unwrap_or(usize::MAX);
    let before = at;
    if block(ui, PRESET, Some(help), |ui| segments(ui, &mut at, &names, Segments::default()))
        && at != before
        && let Some(&preset) = QualityPreset::ALL.get(at)
    {
        preset.apply(state);
        kept = true;
    }
    // The switches keep their values for the next shaded mode.
    let shaded = !state.display.is_wireframe();
    ui.add_enabled_ui(shaded, |ui| {
        let help = "Draw a soft shadow of the model on the floor.";
        kept |= switch_row(ui, GROUND_SHADOW, &mut state.ground_shadow, help);
        let help = "Make the faces of the model darker in their corners.";
        kept |= switch_row(ui, AMBIENT_OCCLUSION, &mut state.ambient_occlusion, help);
    });
    if kept {
        state.persist_view();
    }
}

/// One kit check box. `help` is the hover of the box; a
/// disabled row says `NOT_IN_WIREFRAME`. Returns whether the value changed.
fn switch_row(ui: &mut Ui, label: &str, value: &mut bool, help: &str) -> bool {
    checkbox(ui, label, value).on_hover_text(help).on_disabled_hover_text(NOT_IN_WIREFRAME).changed()
}

/// The kit's segments; true when a segment was picked. #7695 (review): the
/// graphics choice rows take the same guarded flag as every other choice
/// row - the field listed after `..config` wins, so no caller overrides it.
fn segments(ui: &mut Ui, at: &mut usize, names: &[&str], config: Segments<'_>) -> bool {
    let primary = layout::choice_primary(ui, config.enabled.get(*at).copied().unwrap_or(true));
    segments_kit(ui, at, names, Segments { intrinsic: true, compact: true, primary, ..config })
}
