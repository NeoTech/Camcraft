//! External links, update and Assistant controls in the application bar.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

fn opened_url(h: &Harness<'static, ShellUi>) -> Option<String> {
    h.output().platform_output.commands.iter().find_map(|command| {
        if let egui::OutputCommand::OpenUrl(open) = command {
            Some(open.url.clone())
        } else {
            None
        }
    })
}

#[test]
fn the_discord_and_version_controls_open_their_links() {
    let mut h = shell_harness();
    h.state_mut().state.browser_build = true;
    h.run_steps(3);
    let discord = h.get_by_role_and_label(Role::Button, "Discord");
    assert!(
        !super::structural::painted(&h)
            .iter()
            .any(|(text, _)| text == "Discord"),
        "the Discord pill is icon-only"
    );
    discord.click();
    h.step();
    assert_eq!(opened_url(&h).as_deref(), Some(panes::DISCORD_URL));
    h.run_steps(2);
    let version = format!("v{}", crate::build_info::VERSION);
    h.get_by_label(&version).click();
    h.step();
    assert_eq!(opened_url(&h).as_deref(), Some(panes::VERSION_URL));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn discord_and_version_success_clear_the_browser_reason() {
    let mut h = shell_harness();
    h.run_steps(3);
    for (name, id) in [
        ("Discord", "camcraft-discord-browser-result"),
        ("Version", "camcraft-version-browser-result"),
    ] {
        let id = egui::Id::unique(id);
        crate::egui_app::browser_open::record_result(&h.ctx, id, Err("test failure".into()));
        h.run_steps(2);
        assert!(h.state().state.issues_view.reasons.get("Browser").is_some(), "{name} records the failure");
        crate::egui_app::browser_open::record_result(&h.ctx, id, Ok(()));
        h.run_steps(2);
        assert!(h.state().state.issues_view.reasons.get("Browser").is_none(), "{name} clears the failure");
    }
}

#[test]
fn the_assistant_control_toggles_the_ai_chat_panel() {
    let mut h = shell_harness();
    h.run_steps(3);
    assert!(!h.state().state.panels_open.ai_chat);
    h.get_by_role_and_label(Role::Button, "Assistant").click();
    h.run_steps(4);
    assert!(
        h.state().state.panels_open.ai_chat,
        "the Assistant control opens AI Chat through LayoutRequest"
    );
}

#[test]
fn the_update_control_only_appears_for_a_newer_release_and_opens_its_notes() {
    let mut h = shell_harness();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, "Update").is_none());
    h.state_mut().state.update_available = Some(camcraft_app::update_check::ReleaseInfo {
        version: "99.0.0".into(),
        release_notes_url: "https://github.com/NeoTech/Camcraft/releases/tag/v99.0.0".into(),
    });
    h.state_mut().state.browser_build = true;
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Update").click();
    h.step();
    assert_eq!(
        opened_url(&h).as_deref(),
        Some("https://github.com/NeoTech/Camcraft/releases/tag/v99.0.0")
    );
    assert!(
        super::structural::painted(&h)
            .iter()
            .any(|(text, _)| text == "Update to 99.0.0"),
        "the wide title bar names the available version"
    );
}

#[test]
fn the_report_control_is_in_the_title_bar_and_debug_info_stays_in_status() {
    let mut h = shell_harness();
    h.run_steps(3);
    let report = h.get_by_role_and_label(Role::Button, panes::FEEDBACK).rect();
    let debug = h.get_by_label("Debug info").rect();
    assert!(report.top() < 60.0, "Report moved to the title bar: {report:?}");
    assert!(debug.top() > 600.0, "Debug info stays on the status strip: {debug:?}");
    h.get_by_role_and_label(Role::Button, panes::FEEDBACK).click();
    h.run_steps(2);
    assert!(h.state().state.report_open);
}

#[test]
fn the_narrow_bar_keeps_version_reachable_in_more() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(420.0, 768.0));
    h.state_mut().state.browser_build = true;
    h.run_steps(3);
    let version = format!("v{}", crate::build_info::VERSION);
    h.get_by_role_and_label(Role::Button, "More").click();
    h.run_steps(3);
    let bar_bottom = 8.0 + panes::menu_bar_h(&theme::current());
    let version = h
        .query_all_by_role_and_label(Role::Button, &version)
        .find(|node| {
            node.accesskit_node().bounding_box().is_some()
                && node.rect().top() >= bar_bottom
        })
        .unwrap_or_else(|| panic!("Version is absent from the More menu"));
    version.click();
    h.step();
    assert_eq!(opened_url(&h).as_deref(), Some(panes::VERSION_URL));
}
