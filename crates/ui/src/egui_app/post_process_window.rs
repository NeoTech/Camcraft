//! #6571: the Post process window. Post selection and setup are not a tab
//! of Properties: a non-modal in-app window on the SolidCraft kit's `Window`
//! with two pages, like the Machines window. "This setup" holds the post of
//! one setup (the own / document choice, the post picker, the output and
//! program options, the post's own options); "Library" holds the post
//! library (`library`: list, search, detail, favourites). Every change is the
//! command that the Properties page queued before; the window itself is view
//! state, never saved, never undoable. The Browser's Post node, the
//! Browser's View menu and the Issues card open it through
//! `actions::target` / `open_post_window`.
//! Provenance: our own window over the kit `Window` glue (`kit_window`) and
//! the kit's `PageSwitch`; no HSMWorks material involved.

use egui::{Id, Rect, ScrollArea, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::Action;

use super::library_view::frame::{self, Frame};
use super::library_view::place;
use super::machines_window::{PAGES, Page, SETUP_W};
use crate::state::{SetupPage, State, UiTarget};

pub(crate) mod actions;
mod detail;
pub(crate) mod library;
pub(crate) mod pane;
pub(crate) mod rows;

/// The window's title.
pub(crate) const TITLE: &str = "Post process";
/// What the window's ids are salted with.
const HOST: &str = "post-window";
/// The one line that Properties keeps where the post page was.
pub(crate) const IN_WINDOW: &str = "The post of a setup is chosen in the Post process window.";

impl State {
    /// Open the Post process window for setup `name` (`""` - the implicit
    /// context) on its "This setup" page. A second call retargets the open
    /// window and keeps its page.
    pub(crate) fn open_post_window(&mut self, name: &str) {
        if self.post_window.is_none() {
            self.post_pane.page = Page::Setup;
        }
        self.post_window = Some(name.to_owned());
    }

    /// Open the Library page for setup `name`, with the cursor in the search
    /// box ("Change..." of the setup's post).
    pub(crate) fn open_post_library(&mut self, name: &str) {
        self.post_window = Some(name.to_owned());
        self.post_pane.page = Page::Library;
        // The library opens on the post in use, not on an older pick or search.
        self.post_pane.selected = None;
        self.post_pane.browse.show_all();
        library::show(self);
        self.post_pane.browse.focus = true;
    }

    /// The door of `actions::target`: a setup's Post node opens the window
    /// for that setup (and nothing else changes). `false` for each other target.
    pub(crate) fn post_node_opens_window(&mut self, t: &UiTarget) -> bool {
        let UiTarget::SetupNode(name, SetupPage::Post) = t else { return false };
        self.open_post_window(name);
        true
    }
}

fn window_id() -> Id {
    Id::unique(HOST)
}

/// Draw the window when it is open. The title row's close, the footer's
/// Close, or Escape while it is the top window, closes it; nothing is queued
/// then. The footer's primary action and its file actions belong to the
/// Library page.
pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(setup) = state.post_window.clone() else { return };
    let title = if setup.is_empty() { TITLE.to_owned() } else { format!("{TITLE} - {setup}") };
    let on_library = state.post_pane.page == Page::Library;
    let gate = if on_library { library::gate(state) } else { Default::default() };
    let frame = Frame { id: window_id(), icon: "settings", title: &title, primary: &gate.label, ready: gate.why.is_none(), close: "Close", third: None, large: false };
    let (closed, action) = frame::window(
        ctx,
        &frame,
        state,
        |ui, s, body_h| body(ui, s, &setup, body_h),
        |ui, s| {
            if on_library {
                super::kit_window::primary_hint(ui, || gate.hint());
                actions::item_actions(ui, s, HOST);
                super::library_view::item_menu::reason(ui, gate.why.as_deref());
            }
        },
    );
    actions::confirms(ctx, state);
    if closed || action == Action::Cancel {
        state.post_window = None;
    } else if action == Action::Ok && on_library {
        library::assign(state);
    }
}

/// The page switch, then the page, in a block `height` tall.
fn body(ui: &mut Ui, state: &mut State, setup: &str, height: f32) {
    let t = Tokens::get();
    let mut page = state.post_pane.page as usize;
    let (changed, under) = frame::pages(ui, ("post-pages", "post_page"), &PAGES, &mut page, height);
    if changed {
        state.post_pane.page = if page == 0 { Page::Setup } else { Page::Library };
        if page != 0 {
            library::show(state);
        }
    }
    let page = state.post_pane.page;
    let gap = if page == Page::Library { t.space_12 } else { t.space_4 };
    let below = Rect::from_min_max(pos2(under.left(), under.top() + gap), under.max);
    match page {
        Page::Library => place(ui, "post-library", below, |ui| library::page(ui, state, HOST)),
        Page::Setup => {
            let half = (SETUP_W / 2.0).min(below.width() / 2.0);
            let column = Rect::from_x_y_ranges(below.center().x - half..=below.center().x + half, below.y_range());
            place(ui, "post-setup", column, |ui| {
                super::kit_window::wrap_text(ui);
                ScrollArea::vertical().id_salt("post_process_window").auto_shrink([false, false]).show(ui, |ui| {
                    // #3390: keep the gap that the scroll bar needs on the right.
                    super::layout::keep_scroll_gutter(ui, 120.0);
                    solidcraft_ui_kit::scope(ui, |ui| super::setup_pages::post_body(ui, state, (!setup.is_empty()).then_some(setup)));
                });
            });
        }
    }
}
