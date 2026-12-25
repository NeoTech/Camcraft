//! The program window of `camcraft-sim` (#2587): the setup page and the
//! result page, and the check that leads from one to the other.
//! Provenance: our own layout over egui's panels.

use std::path::PathBuf;

use egui::{Button, RichText, Ui};

use super::{Window, ink, setup};
use crate::EXIT_NOT_JUDGED;
use crate::check::report::Kind;
use crate::setup::{ProjectRead, Setup};
use crate::viewer::{Job, load};

/// What a file dialog is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Program,
    Machine,
    Post,
    Project,
}

impl Pick {
    /// The title of the dialog, and the name and extensions of its files.
    /// No extension: each file.
    #[must_use]
    pub fn words(self) -> (&'static str, &'static str, &'static [&'static str]) {
        match self {
            Self::Program => ("Choose the G-code file", "G-code", &["nc", "ngc", "tap", "cnc", "gcode", "gc", "txt", "eia", "mpf"]),
            Self::Machine => ("Choose the machine file", "Machine", &["mch"]),
            Self::Post => ("Choose the post", "Post", &["cps"]),
            Self::Project => ("Choose the CamCraft project", "CamCraft project", &["cc", "camproj"]),
        }
    }
}

/// Asks the user for a file; `None` when cancelled. The program gives the
/// system's dialog, a test its own answer.
pub type Picker = Box<dyn FnMut(Pick) -> Option<PathBuf>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Setup,
    Result,
}

/// A check that was started: its window, and the setup it was started with.
struct Checked {
    setup: Setup,
    window: Window,
}

pub struct Shell {
    setup: Setup,
    page: Page,
    checked: Option<Checked>,
    /// Why the last press of "Check" started nothing.
    problems: Vec<String>,
    /// The last read of the project, with the path and setup it was read for.
    project: Option<(String, String, ProjectRead)>,
    picker: Picker,
}

impl Shell {
    /// The window on its setup page.
    #[must_use]
    pub fn new(setup: Setup, picker: Picker) -> Self {
        Self { setup, page: Page::Setup, checked: None, problems: Vec::new(), project: None, picker }
    }

    #[must_use]
    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// The result page, when a check was started.
    #[must_use]
    pub fn window(&self) -> Option<&Window> {
        self.checked.as_ref().map(|c| &c.window)
    }

    /// Whether the setup is another one than the last check was started with.
    #[must_use]
    pub fn stale(&self) -> bool {
        self.checked.as_ref().is_some_and(|c| c.setup != self.setup)
    }

    /// The exit code when the window closes: the check's, and "not judged"
    /// with no check, or when the setup changed after it.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        match &self.checked {
            Some(c) if c.setup == self.setup => c.window.exit_code(),
            _ => EXIT_NOT_JUDGED,
        }
    }

    /// Start the check of the setup and show its result page, or keep the
    /// setup page and name what is missing.
    pub fn check(&mut self) {
        match self.setup.args() {
            Ok(a) => {
                self.problems.clear();
                let window = Window::new(a.program.clone(), Job::spawn(move || load(&a)));
                self.checked = Some(Checked { setup: self.setup.clone(), window });
                self.page = Page::Result;
            }
            Err(problems) => {
                self.problems = problems;
                self.page = Page::Setup;
            }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        egui::Panel::top("sim-pages").show(ui, |ui| self.bar(ui));
        match (self.page, &mut self.checked) {
            (Page::Result, Some(checked)) => checked.window.draw(ui),
            _ => setup::show(ui, &mut self.setup, &self.problems, &mut self.project, &mut self.picker),
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        // Poll here too, so that a check ends while the setup page is shown.
        let running = self.checked.as_mut().is_some_and(|c| c.window.running());
        if running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.page, Page::Setup, "Setup");
            ui.add_enabled_ui(self.checked.is_some(), |ui| ui.selectable_value(&mut self.page, Page::Result, "Result"));
            ui.separator();
            // One check at a time: a check cannot be stopped.
            let why = "The check of the last setup is not ended";
            if ui.add_enabled(!running, Button::new("Check")).on_disabled_hover_text(why).clicked() {
                self.check();
            }
            if running {
                ui.spinner();
                ui.label("Checking");
            }
            if self.stale() {
                let colour = ink(ui.visuals(), Kind::NotJudged);
                ui.label(RichText::new("The setup changed: the result is of the setup before. Press Check.").color(colour));
            }
        });
    }
}
