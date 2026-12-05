//! The workspace frame (#5228, UI revD slice 3): the panes draw as cards
//! with rounded corners, a thin edge and a soft shadow, a small gap apart
//! and a small gap from the window edge. The ground under them is the 3D
//! view itself (#5354), over the viewport's own colour, so the cards read
//! as raised over the view.
//! The cards behave like docked panes (the UI owners' decision on #5228):
//! open, close, fold, resize and the saved setups are the dock's, as
//! before. Only the look changes here: the dock's style and one shadow
//! layer under the side cards.
//! Provenance: our own code, specced from the egui_dock 0.22 `Style` docs
//! and epaint's `Shadow`; no HSMWorks material involved.

use egui::{Color32, CornerRadius, Rect, Stroke};
use egui_dock::{DockArea, DockState, Style as DockStyle, TabStyle, TabViewer};

use super::{dock, PaneBody};
use crate::egui_app::shell::Tab;
use crate::egui_app::theme::Tokens;

/// The gap between two cards. The gap to the window edge, the ribbon and
/// the status strip is the central panel's own margin (8 pt at the sides, 0 above and 4 below since #5232), so the cards
/// take no height and no outer width from the panes.
pub(crate) const CARD_GAP: f32 = 6.0;
/// The shadow under a side card: its blur width and how far it drops.
const SHADOW_BLUR: u8 = 10;
const SHADOW_DROP: i8 = 2;

/// The dock's style for the card frame: the egui style's dock look, with
/// the cards' gap, corners and edge. The separators keep their hover and
/// drag colours (a resize stays visible); at rest they are the ground.
pub(super) fn card_style(base: &egui::Style, pal: &Tokens) -> DockStyle {
    let mut s = DockStyle::from_egui(base);
    let r = pal.radius_window;
    s.dock_area_padding = None;
    s.main_surface_border_stroke = Stroke::NONE;
    s.main_surface_border_rounding = CornerRadius::ZERO;
    s.separator.width = CARD_GAP;
    s.separator.color_idle = Color32::TRANSPARENT;
    s.tab_bar.corner_radius = CornerRadius { nw: r, ne: r, sw: 0, se: 0 };
    s.tab.tab_body.corner_radius = CornerRadius { nw: 0, ne: 0, sw: r, se: r };
    s.tab.tab_body.stroke = Stroke::new(1.0, pal.border);
    // revD: a pane whose tab bar is hidden (the view while a side pane is
    // folded, `fold::settle`) shows no bar, no drag strip and no "show tab
    // bar" triangle: the dock's button is sized to nothing.
    s.buttons.show_tab_bar_size = 0.0;
    s.buttons.show_tab_bar_hover_expand = 0.0;
    s.buttons.show_tab_bar_color = Color32::TRANSPARENT;
    s.buttons.show_tab_bar_active_color = Color32::TRANSPARENT;
    s.tab.tab_body.hidden_tab_bar_drag_height = Some(0.0);
    s
}

/// How much of the handle shade a card shadow keeps: the shade is made
/// for a sharp edge under a handle, a card's blur wants less of it.
const SHADOW_SHARE: f32 = 0.35;

/// The shadow under one card (the side cards and the ribbon card, #5500). The colour is the theme's handle shade,
/// the one shadow ink that each theme table already holds.
pub(crate) fn shadow(pal: &Tokens) -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, SHADOW_DROP],
        blur: SHADOW_BLUR,
        spread: 0,
        color: pal.handle_shade.gamma_multiply(SHADOW_SHARE),
    }
}

/// The card rect of each side pane of the main area (each leaf that does
/// not hold the viewport), for the shadow layer.
fn side_cards(dock: &DockState<Tab>) -> Vec<Rect> {
    dock.main_surface()
        .iter()
        .filter_map(|n| n.get_leaf())
        .filter(|l| !l.tabs.iter().any(|t| matches!(t, Tab::Viewport)))
        .map(|l| l.rect)
        .filter(|r| r.is_finite() && r.is_positive())
        .collect()
}

/// The dock's tab viewer over our own `PaneBody`: the seam's one bridge
/// from the engine's trait to the shell's pane bodies.
struct Viewer<'a, B: PaneBody + ?Sized> {
    body: &'a mut B,
}

impl<B: PaneBody + ?Sized> TabViewer for Viewer<'_, B> {
    type Tab = Tab;

    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        // Title-derived: stable across frames, collision-free while the
        // dock holds one tab per title.
        egui::Id::unique(tab.title())
    }

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        tab.title().into()
    }

    /// The viewport is permanent: no X, no middle-click close, no
    /// context-menu close. The View door reopens the other panes.
    fn is_closeable(&self, tab: &Self::Tab) -> bool {
        dock::closeable(tab)
    }

    /// The viewport never floats: it stays in the main area, so the main
    /// surface always has a root to reopen panels against.
    fn allowed_in_windows(&self, tab: &mut Self::Tab) -> bool {
        dock::closeable(tab)
    }

    /// The viewport's body is the ground showing through (#5354): it has no
    /// fill and no edge of its own, so no card-coloured strip or line sits
    /// between the gap and the view. The gap and the strip are the same
    /// ground, picture and grid unbroken.
    fn tab_style_override(&self, tab: &Self::Tab, global: &TabStyle) -> Option<TabStyle> {
        matches!(tab, Tab::Viewport).then(|| {
            let mut s = global.clone();
            s.tab_body.stroke = Stroke::NONE;
            s.tab_body.bg_fill = Color32::TRANSPARENT;
            s
        })
    }

    fn clear_background(&self, tab: &Self::Tab) -> bool {
        !matches!(tab, Tab::Viewport)
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        self.body.draw(ui, tab);
    }
}

/// The ground of the workspace in `ui`: the whole central panel.
pub(super) fn ground_of(ui: &egui::Ui) -> Rect {
    ui.clip_rect()
}

/// Draw the whole workspace into `ui`: the ground, the shadow layer, then
/// the dock with the card style. The shadows use this frame's card rects:
/// their slot is taken before the dock draws and filled after it, so they
/// sit under the cards and never lag a resize.
pub(super) fn show<B: PaneBody + ?Sized>(ui: &mut egui::Ui, dock: &mut DockState<Tab>, pal: &Tokens, body: &mut B) {
    let style = card_style(ui.style().as_ref(), pal);
    let view_bar_hidden = super::fold::side_folded(dock);
    // The ground fills the whole central panel, its margin included: the
    // viewport colour, then the 3D view over it (#5354). Painted only, so
    // it takes no pointer: the cards and the viewport pane's own image
    // share the pointer, each in its own rect.
    let ground = ground_of(ui);
    ui.painter().rect_filled(ground, CornerRadius::ZERO, pal.viewport);
    if let Some(tex) = body.ground() {
        egui::Image::from_texture(egui::load::SizedTexture::new(tex, ground.size())).paint_at(ui, ground);
    }
    let slot = ui.painter().add(egui::Shape::Noop);
    DockArea::new(&mut *dock)
        .style(style)
        // revD: the fold law hides the view's tab bar while a side pane is
        // folded (`fold::settle` sets and clears the flag each frame). The
        // dock only honours the flag, and only then offers its "Hide tab
        // bar" item; so the item cannot be offered with a bar that no
        // code of ours would show again: while a side pane is folded the
        // tab menu is off as a whole (the tab's own X and a drag still
        // close and move it), and with the panes open the flag is off.
        .hidable_tab_bars(view_bar_hidden)
        .tab_context_menus(!view_bar_hidden)
        // No per-area close-all: it is the X that took whole panes away
        // by accident. Tabs keep their own X where closable.
        .show_leaf_close_all_buttons(false)
        .show_inside(ui, &mut Viewer { body });
    let sh = shadow(pal);
    let r = CornerRadius::same(pal.radius_window);
    let shapes: Vec<egui::Shape> = side_cards(dock)
        .into_iter()
        .map(|rect| egui::Shape::Rect(sh.as_shape(rect, r)))
        .collect();
    ui.painter().set(slot, egui::Shape::Vec(shapes));
}

/// The tab bar height of the card style, for the fold chips.
pub(super) fn tab_bar_height(ui: &egui::Ui, pal: &Tokens) -> f32 {
    card_style(ui.style().as_ref(), pal).tab_bar.height
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #5228: the card look, as the dock's style holds it.
    #[test]
    fn the_card_style_rounds_the_cards_and_opens_the_gaps() {
        let pal = Tokens::DARK;
        let s = card_style(&egui::Style::default(), &pal);
        assert_eq!(s.dock_area_padding, None, "the panel's margin is the gap at the edge");
        assert!((s.separator.width - CARD_GAP).abs() < f32::EPSILON, "a gap between the cards");
        assert_eq!(s.separator.color_idle, Color32::TRANSPARENT, "the ground shows in the gap");
        assert_eq!(s.main_surface_border_stroke, Stroke::NONE, "no frame round the whole area");
        let r = pal.radius_window;
        assert_eq!(s.buttons.show_tab_bar_size, 0.0, "no triangle for a hidden tab bar");
        assert_eq!(s.tab.tab_body.hidden_tab_bar_drag_height, Some(0.0), "no strip for a hidden tab bar");
        assert_eq!(s.tab_bar.corner_radius, CornerRadius { nw: r, ne: r, sw: 0, se: 0 });
        assert_eq!(s.tab.tab_body.corner_radius, CornerRadius { nw: 0, ne: 0, sw: r, se: r });
        let shade = shadow(&pal).color.a();
        assert!(shade > 0 && shade < pal.handle_shade.a(), "a soft shadow: alpha {shade}");
    }
}
