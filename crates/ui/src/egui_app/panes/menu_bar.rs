//! The in-app menus (#4484): File, Edit, View, Operations, Window and Help
//! (the revD set, #4498), read from the same command table as the ribbon. Since #5232 they
//! sit in the kit's application bar (`app_bar.rs`). Our own design notes
//! (desktop menu-bar convention), no third-party text.

use egui::{Color32, Ui};

use camcraft_app::machine::Kind;
use camcraft_app::operation;

use crate::state::State;

use crate::egui_app::theme::{self, Tokens};

use super::cmd::{Cmd, text_of, tip_of};
use super::gates::{disabled_reason, enabled};
use super::run::run_direct;
use super::table::{self, Menu};
use super::view_menus;

/// The revD mockup's application bar height, in points.
const BAR_H: f32 = 36.0;
/// The space between two menu titles, text to text (revD: about 28 points).
pub(in crate::egui_app) const MENU_GAP: f32 = 28.0;
/// The padding at each side of a menu title's text, in points.
pub(in crate::egui_app) const MENU_PAD: f32 = 6.0;
/// The type size of the menu titles (revD: 13 points).
pub(in crate::egui_app) const MENU_TYPE: f32 = 13.0;

/// The height of the application bar that holds the menus (#5232): the
/// revD mockup's 36 points, or one control row and its margin when the
/// theme is taller. The kit's items (26 points) centre on the bar. Whole
/// points, so the ribbon keeps its pixel grid.
#[must_use]
pub fn menu_bar_h(t: &Tokens) -> f32 {
    (t.control_height + 4.0).max(t.font_row * 1.3 + 6.0).max(BAR_H).round()
}

/// The height of an item that the app draws in the bar (a quick action,
/// the document tab): the kit's item height, cut to the bar.
#[must_use]
pub(super) fn bar_item_h(bar: f32) -> f32 {
    solidcraft_ui_kit::app_bar::ITEM_HEIGHT.min(bar)
}

/// The style of the bar's menu titles: SolidCraft's application bar ink
/// (#655), with a quiet hover and open fill. The menus that open from it
/// keep the window's theme.
pub(super) fn bar_style(pal: &Tokens) -> impl Fn(&mut egui::Style) + Send + Sync + 'static {
    let bar = theme::app_bar(pal);
    move |s: &mut egui::Style| {
        egui::containers::menu::menu_style(s);
        // revD: 13 pt type in the bar.
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(MENU_TYPE));
        s.override_font_id = Some(egui::FontId::proportional(MENU_TYPE));
        s.spacing.button_padding.x = MENU_PAD;
        s.spacing.item_spacing.x = MENU_GAP - 2.0 * MENU_PAD;
        let w = &mut s.visuals.widgets;
        s.visuals.override_text_color = Some(bar.text);
        for (state, fill) in [(&mut w.inactive, Color32::TRANSPARENT), (&mut w.hovered, bar.hover), (&mut w.active, bar.open), (&mut w.open, bar.open)] {
            state.weak_bg_fill = fill;
            state.fg_stroke.color = bar.text;
            state.bg_stroke = egui::Stroke::NONE;
        }
    }
}

/// The menu titles in `list`, in one row of the application bar. Each
/// row runs `run_direct`, the keyboard's path into `crate::actions`, so
/// the menu adds no state change of its own (AGENTS.md "Everything Is a
/// Command").
/// Returns the right edge of the last title: egui's menu bar takes the
/// whole row, so a piece after it is placed from this edge.
pub(super) fn menus(ui: &mut Ui, state: &mut State, pal: &Tokens, list: &[Menu]) -> f32 {
    let machine = camcraft_app::machine::kind_of(&state.world);
    let mut right = ui.cursor().left();
    egui::MenuBar::new().style(bar_style(pal)).ui(ui, |ui| {
        for &m in list {
            let r = ui.menu_button(m.title(), |ui| menu_body(ui, state, m, machine));
            right = right.max(r.response.rect.right());
            // The bar's titles share words with other buttons (the browser's
            // View door, the Setup page): the AccessKit name says "menu".
            let name = format!("{} menu", m.title());
            ui.ctx().accesskit_node_builder(r.response.id, |b| b.set_label(name));
        }
    });
    right
}

/// One open menu: the table's rows for the menu, in menu order. The
/// Operation menu lists its section submenus between its first two groups.
pub(super) fn menu_body(ui: &mut Ui, state: &mut State, m: Menu, machine: Kind) {
    // #4498: the table's groups, with a separator between two groups.
    let mut last = None;
    for r in table::menu_rows(m) {
        if last.is_some_and(|g| g != r.group) {
            ui.separator();
        }
        // The section submenus sit between the setup rows (group 0) and
        // Generate (group 1), as one block with Generate.
        if m == Menu::Operation && r.group == 1 {
            section_menus(ui, state, machine);
        }
        last = Some(r.group);
        // #4498: the View door's rows are submenus in the View menu.
        match r.cmd {
            Cmd::View => submenu(ui, state, r.label, view_menus::panels),
            Cmd::Theme => submenu(ui, state, r.label, view_menus::theme),
            c => item_as(ui, state, c, r.menu_label),
        }
    }
    if m == Menu::Help {
        super::app_bar::help_rows(ui, state);
    }
}

/// #4498: the Operation menu's section submenus, one for each catalog
/// section the machine can run.
fn section_menus(ui: &mut Ui, state: &mut State, machine: Kind) {
    for (s, kinds) in sections(machine) {
        let r = ui.menu_button(s.label(), |ui| {
            for i in kinds {
                item(ui, state, Cmd::Create(i));
            }
        });
        // The submenu arrow is not part of the name.
        let name = s.label();
        ui.ctx().accesskit_node_builder(r.response.id, |b| b.set_label(name));
    }
}

/// A submenu row; its AccessKit name is its title alone.
fn submenu(ui: &mut Ui, state: &mut State, title: &str, body: fn(&mut Ui, &mut State)) {
    let r = ui.menu_button(title, |ui| body(ui, state));
    ui.ctx().accesskit_node_builder(r.response.id, |b| b.set_label(title.to_owned()));
}

/// The catalog sections the machine can run, each with every kind it
/// lists (the pinned ones too: the menu shows the whole catalog).
fn sections(machine: Kind) -> Vec<(operation::Section, Vec<usize>)> {
    operation::shown_for(machine)
        .into_iter()
        .map(|s| (s, s.kinds_for(machine)))
        .filter(|(_, kinds)| !kinds.is_empty())
        .collect()
}

/// One menu row with the ribbon's label.
fn item(ui: &mut Ui, state: &mut State, c: Cmd) {
    item_as(ui, state, c, None);
}

/// One menu row: the table's menu text (#4498) or else the ribbon's label,
/// the table's shortcut hint, the ribbon's enabled rule, and the reason on
/// hover when it is disabled.
fn item_as(ui: &mut Ui, state: &mut State, c: Cmd, menu_text: Option<&str>) {
    let live = enabled(c, state);
    let tip = tip_of(c, state);
    let hover = match disabled_reason(c, state) {
        Some(why) => why.to_owned(),
        None => tip.split('\t').next().unwrap_or_default().to_owned(),
    };
    let text = menu_text.map_or_else(|| text_of(c), str::to_owned);
    let mut button = egui::Button::new(text.as_str());
    if let Some(k) = table::key_hint(c) {
        button = button.shortcut_text(k);
    }
    let resp = ui
        .add_enabled(live, button)
        .on_hover_text(&hover)
        .on_disabled_hover_text(&hover);
    // The row's name is its label alone; the shortcut hint is the tip's.
    let name = super::cmd::access_name(c).map_or(text, str::to_owned);
    ui.ctx().accesskit_node_builder(resp.id, |b| b.set_label(name));
    if resp.clicked() {
        run_direct(c, state);
    }
}

/// Every command the menu bar lists for a machine: the section doors and
/// their kinds, then the table's menu rows. Pure, for the table tests.
#[cfg(test)]
pub(in crate::egui_app) fn menu_cmds(machine: Kind) -> Vec<Cmd> {
    let mut out = Vec::new();
    for (s, kinds) in sections(machine) {
        out.push(Cmd::More(s));
        out.extend(kinds.into_iter().map(Cmd::Create));
    }
    out.extend(table::TABLE.iter().filter(|r| r.menu.is_some()).map(|r| r.cmd));
    out
}

/// Every command the ribbon shows for a machine and its pins: the cells,
/// the section doors and the kinds behind them.
#[cfg(test)]
pub(in crate::egui_app) fn ribbon_cmds(machine: Kind, pinned: &[usize]) -> Vec<Cmd> {
    let mut out = Vec::new();
    for g in super::cmd::ribbon_plan(machine, pinned) {
        if let Some(s) = g.section {
            out.push(Cmd::More(s));
        }
        out.extend(g.cells);
    }
    out
}
