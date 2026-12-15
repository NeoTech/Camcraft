//! #7030: File is the only top-level menu. The former menu command index
//! remains available to command search and the ribbon.
//! Gate map: covers ui::egui_app::panes.
//! Provenance: our own tests over our own menus; no vendor material.

use std::collections::BTreeSet;

use egui::accesskit::Role;
use super::*;

type H = Harness<'static, ShellUi>;

fn button(h: &H, label: &str) -> bool {
    h.query_all_by_role_and_label(Role::Button, label).count() > 0
}

/// File remains the only top-level menu in the application bar.
#[test]
fn the_application_bar_has_only_the_file_menu() {
    let mut h = shell_harness();
    h.run_steps(3);
    assert!(button(&h, panes::FILE_MENU), "File stays in the title bar");
    for title in ["Edit", "View", "Operations", "Window", "Help"] {
        assert!(
            h.query_by_role_and_label(Role::Button, &format!("{title} menu")).is_none(),
            "{title} is not a top-level menu"
        );
    }
}

/// Each table row with a menu is on exactly one menu, and each command of
/// the menus (the operation doors and kinds too) is listed one time.
#[test]
fn every_command_in_the_table_appears_in_exactly_one_menu() {
    let mut seen: Vec<&str> = Vec::new();
    for m in panes::Menu::ALL {
        seen.extend(panes::menu_rows(m).iter().map(|r| r.id));
    }
    let listed: BTreeSet<&str> = seen.iter().copied().collect();
    assert_eq!(listed.len(), seen.len(), "a command is on two menus: {seen:?}");
    let table: BTreeSet<&str> = panes::TABLE.iter().filter(|r| r.menu.is_some()).map(|r| r.id).collect();
    assert_eq!(listed, table, "a table command is on no menu");
    assert!(panes::TABLE.iter().all(|r| r.menu.is_some()), "each command of the table has a menu");
    assert!(panes::menu_rows(panes::Menu::Help).is_empty(), "Help lists no table command");
    for machine in crate::machine_modes::MACHINE_MODES.iter().map(|(k, _, _)| *k) {
        let cmds: Vec<String> = panes::menu_cmds(machine).into_iter().map(panes::id_of).collect();
        let once: BTreeSet<&String> = cmds.iter().collect();
        assert_eq!(once.len(), cmds.len(), "{}: a command is listed twice", machine.word());
    }
}

/// The removed View menu no longer duplicates the controls that remain in
/// command search and the ribbon.
#[test]
fn view_commands_stay_indexed_without_a_top_level_view_menu() {
    let mut h = shell_harness();
    h.run();
    assert!(
        h.query_by_role_and_label(Role::Button, "View menu").is_none(),
        "View is not painted in the bar"
    );
    assert!(
        panes::search_hits(&h.state().state, "toggle projection")
            .iter()
            .any(|hit| hit.path.starts_with("View")),
        "the old View command remains searchable"
    );
}

/// #5964: View > Theme keeps the short list (the kit's themes are not
/// rows of it) and its "More themes…" row opens the Settings window, whose
/// theme list has every theme.
#[test]
fn settings_remains_reachable_without_the_view_menu() {
    let mut h = shell_harness();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, super::super::settings_drop::SETTINGS).click();
    h.run_steps(3);
    assert!(h.state().state.settings.open, "Settings opens its full theme list");
    assert!(h.query_by_role_and_label(Role::Button, "View menu").is_none());
}

/// The submenu rows follow the "…" rule too: Panel setups and Browse open a
/// dialog or a prompt, and no other row of the two submenus ends with it.
#[test]
fn submenu_rows_end_with_an_ellipsis_only_where_they_open_a_dialog() {
    assert_eq!(panes::dots("Panel setups..."), "Panel setups\u{2026}");
    assert_eq!(panes::dots("Browse..."), "Browse\u{2026}");
    assert_eq!(panes::dots("Reset layout"), "Reset layout");
    let h = shell_harness();
    let mut texts: Vec<String> = crate::egui_app::layout::ROWS.iter().map(|r| panes::dots(crate::egui_app::layout::row_label(*r))).collect();
    texts.extend(h.state().state.theme_options().iter().map(|(l, _)| panes::dots(l)));
    let dotted: Vec<&String> = texts.iter().filter(|t| t.ends_with('\u{2026}')).collect();
    assert_eq!(dotted, ["Panel setups\u{2026}", "Browse\u{2026}"], "the rows that end with the ellipsis");
    assert!(texts.iter().all(|t| !t.contains("...")), "no row ends with three dots: {texts:?}");
}

/// The old menu rows keep their decided order in the command index.
#[test]
fn operations_and_window_commands_keep_their_index_order() {
    let labels: Vec<&str> = panes::menu_rows(panes::Menu::Operation)
        .iter()
        .map(|row| row.menu_label.unwrap_or(row.label))
        .collect();
    assert!(labels.starts_with(&["Setups", "Stock", "Origin"]));
    assert!(
        panes::menu_rows(panes::Menu::Operation)
            .iter()
            .any(|row| row.cmd == super::super::panes::Cmd::Run)
    );
    assert!(labels.ends_with(&["Simulate", "Paths", "Deviate"]));
    assert_eq!(
        panes::menu_rows(panes::Menu::Window)
            .iter()
            .map(|row| row.label)
            .collect::<Vec<_>>(),
        ["Tools"]
    );
}

fn one_menu_remains_reachable_at(width: f32) {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(width, 768.0));
    h.run_steps(4);
    assert!(button(&h, panes::FILE_MENU), "File remains reachable at {width}");
    assert!(button(&h, super::super::home::HOME), "Home remains reachable at {width}");
}

/// The simplified bar keeps its two leading controls at narrow widths.
#[test]
fn the_narrow_bar_keeps_file_and_home() {
    one_menu_remains_reachable_at(700.0);
    one_menu_remains_reachable_at(420.0);
}
