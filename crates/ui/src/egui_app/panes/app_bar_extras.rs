//! App-owned application-bar controls: update, Discord and Assistant.
//! Provenance: CamCraft original glyphs and UI over the existing public
//! link, update and dock APIs; no Autodesk material.

use egui::{Color32, Id, Rect, Sense, Ui, Vec2};
use solidcraft_ui_kit::app_bar::{ITEM_ICON_SIZE, PILL_HEIGHT, Pill};

use crate::egui_app::theme::{self, Tokens};
use crate::egui_app::{browser_open, donate, settings_drop};
use crate::state::{LayoutRequest, Panel, State};

pub(super) const DISCORD: &str = "Discord";
pub(super) const ASSISTANT: &str = "Assistant";
pub(super) const UPDATE: &str = "Update";
pub(in crate::egui_app) const HIDE_DONATE: &str = "Hide Donate";
pub(in crate::egui_app) const DISCORD_URL: &str = "https://discord.gg/bBWjkAgX5";
pub(in crate::egui_app) const VERSION_URL: &str =
    "https://github.com/NeoTech/Camcraft/releases";

/// Name kit-owned widgets that the host cannot label at draw time. Hidden
/// widgets receive no builder, so they never become bounds-free AccessKit
/// nodes.
pub(super) fn name_kit_widgets(
    ui: &Ui,
    version: &str,
    settings_visible: bool,
    version_visible: bool,
    overflow_visible: bool,
) {
    let ctx = ui.ctx();
    ctx.accesskit_node_builder(ui.scope_id().with(("ab", "file")), |builder| {
        builder.set_label(super::app_bar::FILE_MENU);
    });
    if settings_visible {
        ctx.accesskit_node_builder(ui.scope_id().with("sc_prefs_button"), |builder| {
            builder.set_role(egui::accesskit::Role::Button);
            builder.set_label(settings_drop::SETTINGS);
        });
    }
    if version_visible {
        ctx.accesskit_node_builder(ui.scope_id().with("sc_version_link"), |builder| {
            builder.set_role(egui::accesskit::Role::Button);
            builder.set_label(version);
        });
    }
    if overflow_visible {
        ctx.accesskit_node_builder(ui.scope_id().with(("ab", "overflow")), |builder| {
            builder.set_role(egui::accesskit::Role::Button);
            builder.set_label("More");
        });
    }
}

fn discord_result_id() -> Id {
    Id::unique("camcraft-discord-browser-result")
}

fn version_result_id() -> Id {
    Id::unique("camcraft-version-browser-result")
}

fn discord_hidden_id() -> Id {
    Id::unique("camcraft-app-bar-discord-hidden")
}

fn donate_hidden_id() -> Id {
    Id::unique("camcraft-app-bar-donate-hidden")
}

#[must_use]
pub(super) fn donate_hidden(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(donate_hidden_id()).unwrap_or(false))
}

pub(super) fn hide_donate(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(donate_hidden_id(), true));
}

pub(super) fn donate_pill(pal: &Tokens, labelled: bool) -> Pill<'static> {
    Pill {
        id: "donate",
        icon: "heart",
        label: donate::DONATE,
        labelled,
        tip: donate::TIP,
        hide_tip: "Hide the Donate link until the next start",
        name: donate::DONATE,
        hide_name: HIDE_DONATE,
        fill: theme::app_bar(pal).open,
        ink: theme::app_bar(pal).text,
    }
}

#[must_use]
pub(super) fn discord_hidden(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(discord_hidden_id()).unwrap_or(false))
}

pub(super) fn hide_discord(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(discord_hidden_id(), true));
}

pub(super) fn discord_pill() -> Pill<'static> {
    Pill {
        id: "discord",
        icon: "discord",
        label: "",
        labelled: false,
        tip: "Join the CamCraft Discord",
        hide_tip: "Hide the Discord link until the next start",
        name: DISCORD,
        hide_name: "Hide Discord",
        fill: Color32::from_rgb(88, 101, 242),
        ink: Color32::WHITE,
    }
}

pub(super) fn poll_links(ctx: &egui::Context, state: &mut State) {
    if let Some(result) = browser_open::take_result(ctx, discord_result_id()) {
        match result {
            Ok(()) => {
                state.clear_reason("Browser");
                *state.status = "Discord: Opened the community link in the browser".into();
            }
            Err(error) => state.fail(
                "Browser",
                "Discord: could not open the browser",
                format!("{error}. Open {DISCORD_URL}"),
            ),
        }
    }
    if let Some(result) = browser_open::take_result(ctx, version_result_id()) {
        match result {
            Ok(()) => {
                state.clear_reason("Browser");
                *state.status = "Version: Opened the releases page in the browser".into();
            }
            Err(error) => state.fail(
                "Browser",
                "Version: could not open the browser",
                format!("{error}. Open {VERSION_URL}"),
            ),
        }
    }
}

pub(super) fn open_discord(ui: &Ui, state: &State) {
    browser_open::open(
        ui,
        state.browser_build,
        "camcraft-discord-browser",
        discord_result_id(),
        DISCORD_URL,
    );
}

pub(super) fn open_version(ui: &Ui, state: &State) {
    browser_open::open(
        ui,
        state.browser_build,
        "camcraft-version-browser",
        version_result_id(),
        VERSION_URL,
    );
}

pub(super) fn update_label(release: &camcraft_app::update_check::ReleaseInfo) -> String {
    format!("{UPDATE} to {}", release.version)
}

pub(super) fn update_width(
    ctx: &egui::Context,
    release: &camcraft_app::update_check::ReleaseInfo,
) -> f32 {
    solidcraft_ui_kit::app_bar::chip_width(ctx, Some(&update_label(release)))
}

pub(super) fn update_button(
    ui: &mut Ui,
    state: &mut State,
    rect: Rect,
    labelled: bool,
    release: &camcraft_app::update_check::ReleaseInfo,
    pal: &Tokens,
) {
    let full_label = update_label(release);
    let label = labelled
        .then(|| {
            if solidcraft_ui_kit::app_bar::chip_width(ui.ctx(), Some(&full_label)) <= rect.width() {
                Some(full_label.as_str())
            } else if solidcraft_ui_kit::app_bar::chip_width(ui.ctx(), Some(UPDATE)) <= rect.width() {
                Some(UPDATE)
            } else {
                None
            }
        })
        .flatten();
    let response = ui.interact(
        rect,
        ui.scope_id().with("camcraft-titlebar-update"),
        Sense::click(),
    );
    let tip = format!("Update available: v{}", release.version);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, UPDATE));
    let fill = if response.hovered() || response.has_focus() {
        pal.accent_hover
    } else {
        pal.accent_fill()
    };
    ui.painter().rect_filled(rect, PILL_HEIGHT / 2.0, fill);
    let ink = theme::on_accent(pal);
    let glyph = Rect::from_center_size(
        rect.left_center() + Vec2::new(14.0, 0.0),
        Vec2::splat(ITEM_ICON_SIZE),
    );
    solidcraft_ui_kit::icons::paint_ink(ui.painter(), glyph, "update", ink);
    if let Some(label) = label {
        ui.painter().text(
            glyph.right_center() + Vec2::new(5.0, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.0),
            ink,
        );
    }
    if response.on_hover_text(tip).clicked() {
        crate::egui_app::update_notice::open_notes(ui, state, release);
    }
}

pub(super) fn assistant_button(ui: &mut Ui, state: &mut State, rect: Rect, pal: &Tokens) {
    let skin = theme::app_bar(pal);
    let response = ui.interact(
        rect,
        ui.scope_id().with("camcraft-titlebar-assistant"),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ASSISTANT));
    let open = state.panels_open.get(Panel::AiChat);
    if open || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(1.0, 3.0)),
            solidcraft_ui_kit::app_bar::ITEM_RADIUS,
            if open { skin.open } else { skin.hover },
        );
    }
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(ITEM_ICON_SIZE));
    solidcraft_ui_kit::icons::paint_ink(ui.painter(), glyph, "assistant", skin.text);
    if response.on_hover_text("Toggle Assistant").clicked() {
        state.layout_request = Some(LayoutRequest::Toggle(Panel::AiChat));
    }
}
