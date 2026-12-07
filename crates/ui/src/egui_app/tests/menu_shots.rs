//! #5959: before/after evidence of the menus on the kit - the Display menu,
//! the operation page's more-menu and the status line's copy menu.
//! Opt-in: an ignored test that writes PNGs only when
//! `CAMCRAFT_5959_SHOTS_OUT` names a folder.
//! Gate map: evidence only; asserts nothing about the menus.
//! Provenance: our own test, specced from the egui_kittest vendored
//! sources; no HSMWorks material involved.

use super::*;
use egui_kittest::kittest::Queryable;

fn shot(h: &mut Harness<'static, ShellUi>, out: &std::path::Path, name: &str) {
    h.run_steps(4);
    h.render().expect("render").save(out.join(name)).expect("save image");
}

#[test]
#[ignore = "evidence generator: opt-in with CAMCRAFT_5959_SHOTS_OUT"]
fn render_menu_evidence_5959() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    let Some(out) = std::env::var_os("CAMCRAFT_5959_SHOTS_OUT").map(std::path::PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&out);
    let size = Vec2::new(1366.0, 768.0);
    // The Display menu.
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let p = hud(h.state()).nav_rect(viewcube::Nav::Display).center();
    click_viewport(&mut h, p);
    shot(&mut h, &out, "display_menu.png");
    // The more-menu of the operation page.
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    h.get_by_label(super::super::op_page::MENU_NAME).click();
    shot(&mut h, &out, "op_more_menu.png");
    // The copy menu of the status line.
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.status = "Contour1: the tool does not reach the wall".to_owned();
    h.run_steps(3);
    h.get_by_label("Contour1: the tool does not reach the wall").click_secondary();
    shot(&mut h, &out, "copy_menu.png");
}
