//! The window of `camcraft-sim` (#2587, feature `window`): the NC program,
//! the findings of its check beside it, and the verdict above.
//! Provenance: our own layout over egui's panels and virtual scroll area.

use std::ops::Range;

use egui::{Color32, RichText, ScrollArea, Ui, Visuals};

use crate::check::report::Kind;
use crate::viewer::{Job, Model, State};
use crate::{EXIT_BAD_INPUT, EXIT_FAILED, EXIT_NOT_JUDGED};

mod findings;
mod program;

pub struct Window {
    path: String,
    job: Job,
    view: View,
}

/// What the window keeps between frames besides the model.
#[derive(Default)]
struct View {
    /// The NC line to bring into view at the next draw.
    to_line: Option<usize>,
    /// The finding to bring into view at the next draw.
    to_finding: Option<usize>,
    lines: Range<usize>,
    findings: Range<usize>,
}

impl Window {
    #[must_use]
    pub fn new(path: String, job: Job) -> Self {
        Self { path, job, view: View::default() }
    }

    /// Select a finding and bring its line into view.
    pub fn select(&mut self, finding: usize) {
        if let State::Done(model) = self.job.poll() {
            self.view.to_line = model.select_finding(finding);
        }
    }

    #[must_use]
    pub fn model(&self) -> Option<&Model> {
        match self.job.state() {
            State::Done(model) => Some(model),
            _ => None,
        }
    }

    /// The indexes (from 0) of the NC rows that the last draw laid out.
    #[must_use]
    pub fn drawn_lines(&self) -> Range<usize> {
        self.view.lines.clone()
    }

    /// The indexes of the finding rows that the last draw laid out.
    #[must_use]
    pub fn drawn_findings(&self) -> Range<usize> {
        self.view.findings.clone()
    }

    /// The exit code of the program when the window closes: the check's,
    /// and "not judged" for a check that has not ended.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        match self.job.state() {
            State::Running => EXIT_NOT_JUDGED,
            State::Done(model) => model.exit_code(),
            State::Failed(_) => EXIT_BAD_INPUT,
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        match self.job.poll() {
            State::Running => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!("Checking {} - no verdict yet", self.path));
                    });
                });
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
            State::Failed(why) => {
                egui::CentralPanel::default().show(ui, |ui| {
                    let colour = ink(ui.visuals(), Kind::Fail);
                    ui.label(RichText::new("ERROR - the program was not checked").heading().color(colour));
                    ui.label(&self.path);
                    ScrollArea::vertical().show(ui, |ui| ui.label(why.as_str()));
                });
            }
            State::Done(model) => checked(ui, &self.path, model, &mut self.view),
        }
    }
}

/// The colour of a kind. egui's stock red, orange and weak grey read under
/// 4.5:1 (WCAG 2.x) on its panels, so those are ours, for each theme.
fn ink(visuals: &Visuals, kind: Kind) -> Color32 {
    let pick = |dark, light| if visuals.dark_mode { dark } else { light };
    match kind {
        Kind::Fail => pick(Color32::from_rgb(0xFF, 0x50, 0x50), Color32::from_rgb(0xB0, 0, 0)),
        Kind::NotJudged => pick(Color32::from_rgb(0xFF, 0x8F, 0), Color32::from_rgb(0x9A, 0x4A, 0)),
        Kind::Pass => visuals.text_color(),
        Kind::Note => pick(Color32::from_gray(135), Color32::from_gray(100)),
    }
}

/// The colour of a text that steps back: a note, a line number, a hint.
fn weak(visuals: &Visuals) -> Color32 {
    ink(visuals, Kind::Note)
}

fn checked(ui: &mut Ui, path: &str, model: &mut Model, view: &mut View) {
    egui::Panel::top("sim-verdict").show(ui, |ui| {
        let kind = match model.exit_code() {
            EXIT_FAILED => Kind::Fail,
            EXIT_NOT_JUDGED => Kind::NotJudged,
            _ => Kind::Pass,
        };
        let colour = ink(ui.visuals(), kind);
        ui.label(RichText::new(model.verdict()).heading().color(colour));
        ui.label(format!("{path} - {} FAIL, {} NOT JUDGED", model.fail_count(), model.not_judged_count()));
        for (check, n) in model.withheld() {
            let colour = ink(ui.visuals(), Kind::Fail);
            ui.label(RichText::new(format!("FAIL  {check}: {n} more findings are not listed, and their lines are not marked")).color(colour));
        }
    });
    egui::Panel::right("sim-findings").default_size(420.0).resizable(true).show(ui, |ui| findings::show(ui, model, view));
    egui::CentralPanel::default().show(ui, |ui| program::show(ui, model, view));
}

/// The colour of a text in a row: on a selected row, egui's ink for a
/// selection, since a kind colour or a weak one does not read there.
fn on_row(visuals: &Visuals, selected: bool, colour: Color32) -> Color32 {
    if selected { visuals.selection.stroke.color } else { colour }
}

/// Scroll `area` so that `row` of `rows` rows, `pitch` high, is in the middle.
/// The offset stays in range: egui springs an overscroll back over frames.
fn scrolled(area: ScrollArea, ui: &Ui, row: usize, rows: usize, pitch: f32) -> ScrollArea {
    let height = ui.available_height();
    let max = (rows as f32 * pitch - height).max(0.0);
    area.vertical_scroll_offset((row as f32 * pitch - (height - pitch) * 0.5).clamp(0.0, max))
}

/// At most `max` characters of `text`, so that a huge line costs a frame little.
fn cut(text: &str, max: usize) -> std::borrow::Cow<'_, str> {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{} [cut]", &text[..end]).into(),
        None => text.into(),
    }
}
