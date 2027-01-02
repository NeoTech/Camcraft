//! #8396: the graphics system of the Settings window. A pick waits for Apply
//! before the per-user file takes it, a new pick forgets the lost backends,
//! and "Restore page defaults" goes back to automatic.
//! Gate map: covers ui::egui_app::settings_graphics, ui::egui_app::gpu_memory.
//! Provenance: our own tests over our own page; no vendor material.

use super::snapshot::pick;
use super::*;
use crate::egui_app::gpu_memory;
use crate::egui_app::settings_graphics::{GRAPHICS_SYSTEM, TRY_AGAIN};

#[test]
fn a_graphics_system_is_kept_on_apply_and_forgets_the_lost_backends() {
    let dir = temp_dir("graphics-system");
    let file = dir.join(prefs::FILE_NAME);
    let lost = gpu_memory::beside(&file);
    std::fs::write(&lost, "vulkan\n").expect("the record of the test");
    let mut h = open_on(&dir, Section::Device);
    assert_eq!(combo_value(&h, GRAPHICS_SYSTEM).as_deref(), Some("Automatic"));
    // Every system but macOS offers OpenGL and Vulkan.
    let (words, id) = if cfg!(target_os = "macos") { ("Metal", "metal") } else { ("OpenGL", "gl") };
    pick(&mut h, GRAPHICS_SYSTEM, words);
    assert_eq!(h.state().state.session_prefs.gpu_backend.as_deref(), Some(id));
    assert_eq!(prefs::load(&file).0.gpu_backend, None, "held until Apply or OK");
    assert!(lost.exists(), "the record stays until the choice is written");
    apply(&mut h);
    assert_eq!(prefs::load(&file).0.gpu_backend.as_deref(), Some(id), "Apply writes it");
    assert!(!lost.exists(), "a new choice tries each backend again");
    press(&mut h, settings::RESET);
    assert_eq!(h.state().state.session_prefs.gpu_backend, None, "the reset is automatic");
    press(&mut h, settings::OK);
    assert_eq!(prefs::load(&file).0.gpu_backend, None, "the reset is kept");
    assert!(h.state().state.pending.is_empty(), "a setting, never a command");
}

/// The way out for a person on Automatic: no new choice is needed.
#[test]
fn try_again_empties_the_record_and_keeps_the_choice() {
    let dir = temp_dir("graphics-try-again");
    let lost = gpu_memory::beside(&dir.join(prefs::FILE_NAME));
    std::fs::write(&lost, "vulkan\n").expect("the record of the test");
    let mut h = open_on(&dir, Section::Device);
    press(&mut h, TRY_AGAIN);
    assert!(!lost.exists(), "each system is tried again");
    assert_eq!(h.state().state.session_prefs.gpu_backend, None);
}
