//! The setup that the user works in is the active one. A click on a setup, on one
//! of its operations or program entries, on its radio or on its row in Issues
//! makes it active as view state: no undo step, and the project is not changed.
//! `State::show` asks for it (`subject`), and this file has the rules that keep the
//! other readers of the active setup in step:
//!
//! - The page of an operation is never open while another setup is active.
//! - Undo and Redo keep the setup of the page that is open.
//! - An agent keeps the setup that it made active, also while the user looks at
//!   another one.
//! - What the project says is as old as before a look (`document_version`).
//!
//! Provenance: our own view-state law; no vendor material.

use camcraft_app::commands::ActivateSetup;
use camcraft_app::{machine, machine_modes, model, program_entry, setup, setup_mount};

use crate::state::{CommandKind, ErrorScope, SetupPage, State, UiTarget};

/// What the looks of the user leave: view state, never saved.
#[derive(Debug, Default)]
pub(crate) struct Looks {
    /// How many times a look counted the document on.
    count: u64,
    /// The setup that an agent made active: its calls work on it.
    agent: Option<String>,
    /// The same for the chat of the window. A new turn starts at the setup
    /// that the window shows, as the turn tells the chat.
    chat: Option<String>,
}

/// The active setup before an undo, and the setups of the document then.
pub(crate) struct Stood(Option<String>, Vec<String>);

/// The cursor of the window while an agent's call runs.
pub(crate) struct Window {
    stored: Option<String>,
    at: Option<String>,
}

impl State {
    /// `doc_version` without the looks: the document is the same one after a look.
    /// What was read from the document itself keeps this number; a picture of the
    /// active setup keeps `doc_version`.
    pub(crate) fn document_version(&self) -> u64 {
        self.doc_version.wrapping_sub(self.looks.count)
    }

    /// The setup of the operation or the program entry `name`.
    pub(crate) fn setup_of(&self, name: &str) -> Option<String> {
        model::find_by_name(&self.world, name).and_then(|e| program_entry::effective_setup(&self.world, &e))
    }

    /// The setup that a page belongs to. `None` for a page of the document, and for
    /// Stock and Work zero, which are pages of the active setup.
    pub(crate) fn setup_of_page(&self, page: &UiTarget) -> Option<String> {
        match page {
            UiTarget::Operation(n) => self.setup_of(n),
            UiTarget::SetupNode(n, _) => Some(n.clone()).filter(|n| setup::exists(&self.world, n)),
            _ => None,
        }
    }

    /// The setup of the marked row: what a paste goes to.
    pub(crate) fn marked_setup(&self) -> Option<String> {
        let picked = self.selection().first_name(&self.world).filter(|n| {
            model::find_by_name(&self.world, n).is_some_and(|e| program_entry::is_entry(&self.world, &e) || model::is_operation(&self.world, &e))
        });
        picked.and_then(|n| self.setup_of(&n)).or_else(|| self.setup_of_page(&self.pane_target())).or_else(|| setup::active(&self.world))
    }

    /// Make `name` the active setup as view state (`None`: the first one). An unknown
    /// name is refused, as the command refuses it.
    pub(crate) fn follow_setup(&mut self, name: Option<String>) {
        // The page of an operation of another setup is left with this: its edits go in
        // first. When the document refuses them, the page and the setup stay.
        let left = self.open_operation().is_some_and(|n| self.setup_of(n) != name);
        if left && !self.flush_open_page("the setup stays") {
            return;
        }
        let before = machine::kind_of(&self.world);
        if self.look_at_setup(name.as_deref()) {
            *self.status = active_line(&self.world, before);
        }
    }

    /// [`Self::follow_setup`] without a line. Whether the active setup is another one now.
    pub(crate) fn look_at_setup(&mut self, name: Option<&str>) -> bool {
        let was = setup::active(&self.world);
        if name.is_some() && was.as_deref() == name {
            self.leave_foreign_operation();
            return false;
        }
        match ActivateSetup::new(&self.world, name) {
            Ok(look) => look.follow(&self.world),
            Err(err) => {
                self.refuse(ErrorScope::Setup, format!("setup not activated: {err}"));
                return false;
            }
        }
        // The view, the heights, the stock and the ribbon read the active setup.
        self.doc_version = self.doc_version.wrapping_add(1);
        self.looks.count = self.looks.count.wrapping_add(1);
        self.leave_foreign_operation();
        setup::active(&self.world) != was
    }

    /// The page of an operation of another setup gives way to the page of the active
    /// one: its heights, its picks and its path have no place over this stock.
    pub(crate) fn leave_foreign_operation(&mut self) {
        // The click that waits in the queue has its page already.
        if self.pending.iter().any(|c| matches!(c.act(), CommandKind::ActivateSetup(_))) {
            return;
        }
        let page = self.pane_target();
        let Some(active) = setup::active(&self.world) else { return };
        if matches!(page, UiTarget::Operation(_)) && self.setup_of_page(&page).is_some_and(|of| of != active) {
            self.land_on(UiTarget::SetupNode(active, SetupPage::Settings));
        }
    }

    /// The operation of the open page is in another setup now: that one is the active one.
    pub(crate) fn seat_page(&mut self) {
        let page = self.pane_target();
        if matches!(page, UiTarget::Operation(_)) && let Some(of) = self.setup_of_page(&page) {
            self.look_at_setup(Some(&of));
        }
    }

    /// Before an undo or a redo.
    pub(crate) fn setup_stands(&self) -> Stood {
        Stood(setup::active(&self.world), setup::names(&self.world))
    }

    /// After it: a step that makes, deletes or moves a setup has a cursor of its own,
    /// from the time when it was made. The setup of the page that is open counts, then
    /// the one that was active. A step that only made a setup active takes that back.
    pub(crate) fn setup_stays(&mut self, was: Stood) {
        let Stood(active, names) = was;
        let page = self.pane_target();
        let moved = setup::names(&self.world) != names;
        let mine = match &page {
            UiTarget::Operation(_) => self.setup_of_page(&page),
            _ if moved => self.setup_of_page(&page).or(active),
            _ => None,
        };
        if let Some(mine) = mine.filter(|n| setup::exists(&self.world, n)) {
            self.look_at_setup(Some(&mine));
        }
    }

    /// An agent's call starts: the setup that it made active is the active one for
    /// the call. The window gets its own back in [`Self::agent_left`].
    pub(crate) fn agent_works(&mut self, chat: bool) -> Window {
        let stored = setup::stored_active(&self.world);
        let own = if chat { &self.looks.chat } else { &self.looks.agent };
        if let Some(own) = own.clone().filter(|n| setup::exists(&self.world, n)) {
            setup::set_active(&self.world, Some(own));
        }
        Window { stored, at: setup::active(&self.world) }
    }

    /// The call is over. When it made a setup active, the agent keeps that one and the
    /// window shows it, as before. `asked`: the call was `activate_setup`.
    /// Gives the setup of the agent when the window shows another one.
    pub(crate) fn agent_left(&mut self, chat: bool, window: Window, asked: bool) -> Option<String> {
        let now = setup::active(&self.world);
        let moved = now != window.at;
        if moved || asked {
            *(if chat { &mut self.looks.chat } else { &mut self.looks.agent }) = now.clone();
        }
        let gone = window.stored.as_ref().is_some_and(|n| !setup::exists(&self.world, n));
        if moved || gone {
            return None;
        }
        setup::set_active(&self.world, window.stored);
        now.filter(|n| setup::active(&self.world).as_ref() != Some(n))
    }

    /// Tests: an agent makes `name` active, with its undo step and past the queue.
    #[cfg(test)]
    pub(crate) fn agent_activates(&mut self, name: &str) {
        self.history.execute(&self.world, ActivateSetup::new(&self.world, Some(name)).expect("a setup"));
        self.doc_version += 1;
    }

    /// The chat gets the setup that the window shows with each turn.
    pub(crate) fn chat_turn_starts(&mut self) {
        self.looks.chat = None;
    }
}

/// "Setup2 is active · Milling on Fehlmann Picomax 55", plus "· the ribbon
/// shows its operations" when the machine kind changed with it.
fn active_line(world: &camcraft_app::world::World, before: machine::Kind) -> String {
    let Some(name) = setup::active(world) else { return "No setup is active".to_owned() };
    let kind = setup_mount::kind_of_setup(world, Some(&name));
    let words = machine_modes::mode_row(kind).map_or("this machine kind", |(_, caption, _)| caption);
    let on = setup_mount::machine_label(&setup_mount::machine_of(world, Some(&name)));
    let ribbon = if kind == before { "" } else { " \u{b7} the ribbon shows its operations" };
    format!("{name} is active \u{b7} {words} on {on}{ribbon}")
}
