//! The window of `camcraft-sim` (#2587, feature `window`), in the layout of
//! #9456: the top bar and the ribbon, the 3D view in the middle with its
//! cards over it, the NC program at the right with the tool list under it,
//! and the status bar below.
//! Provenance: our own layout over egui's panels and virtual scroll area.

use std::ops::Range;

use egui::{Color32, RichText, ScrollArea, Ui, UiBuilder, Visuals};

use crate::check::report::Kind;
use crate::playback::{Camera, Picture};
use crate::viewer::{Job, Model, State};
use crate::{EXIT_BAD_INPUT, EXIT_FAILED, EXIT_NOT_JUDGED};

mod findings;
pub mod look;
mod program;
mod ribbon;
mod scene;
mod status;
mod tools;
mod top;

use look::ink;
/// The colours of the machine's edges: the spindle side, the work side.
pub use scene::{HEAD as MACHINE_HEAD, WORK as MACHINE_WORK};
/// The line of a move of the path of the tool: a rapid or a feed, at its stage.
pub use scene::path_pen;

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
    /// The NC line of the playhead at the last draw.
    played: Option<usize>,
    scene: scene::Scene,
    /// Whether the card of the findings is open, when the user or a
    /// selection said so; `None` until then.
    checks: Option<bool>,
    /// The width of the listing at the last draw.
    side: Option<f32>,
    /// The T number of the tool whose pop-up is open, and whether a click
    /// opened it since the last draw.
    tool: Option<u32>,
    tool_new: bool,
    /// The tool of the playhead at the last draw.
    tool_at: Option<u32>,
    /// The row of the tool list that takes the focus at the next draw: the
    /// row whose pop-up closed.
    tool_focus: Option<u32>,
}

/// The least width of the 3D view, and of the listing at its side.
const VIEW_MIN: f32 = 520.0;
const SIDE_MIN: f32 = 240.0;
/// The least size of the window, in points. A screen of 1280 by 720 points,
/// which 1920 by 1080 pixels are at a scale of 150 %, has 640 points for a
/// window that fills it, under its title bar and over the task bar. From
/// this size up, no card of the 3D view lies on another.
pub const LEAST_SIZE: [f32; 2] = [760.0, 640.0];

impl Window {
    #[must_use]
    pub fn new(path: String, job: Job) -> Self {
        Self { path, job, view: View::default() }
    }

    /// The window in `ctx`, with its look (`look::install`). The program makes its window
    /// with this: the look is not a second call, which it can lose.
    #[must_use]
    pub fn open(ctx: &egui::Context, path: String, job: Job) -> Self {
        look::install(ctx);
        Self::new(path, job)
    }

    /// Select a finding, and bring its row and its line into view.
    pub fn select(&mut self, finding: usize) {
        if let State::Done(model) = self.job.poll()
            && finding < model.findings().len()
        {
            self.view.to_line = model.select_finding(finding);
            // Show what is selected: the findings open at its row.
            self.view.to_finding = Some(finding);
        }
    }

    /// The newest 3D picture.
    #[must_use]
    pub fn picture(&self) -> Option<&Picture> {
        self.view.scene.picture()
    }

    /// The eye of the 3D pane.
    #[must_use]
    pub fn camera(&self) -> Option<Camera> {
        self.view.scene.camera()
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
        // Also while the check runs and when it did not run: the bar has no result.
        top::show(ui, &self.path);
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

/// The colour of a text that steps back: a note, a line number, a hint.
fn weak(visuals: &Visuals) -> Color32 {
    ink(visuals, Kind::Note)
}

/// The kind of the result of the check.
fn result_kind(model: &Model) -> Kind {
    match model.exit_code() {
        EXIT_FAILED => Kind::Fail,
        EXIT_NOT_JUDGED => Kind::NotJudged,
        _ => Kind::Pass,
    }
}

fn checked(ui: &mut Ui, path: &str, model: &mut Model, view: &mut View) {
    // Before each panel, so that the listing and the picture have one playhead.
    if let Some(playback) = model.playback_mut()
        && playback.transport.playing()
    {
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        playback.transport.advance(f64::from(dt));
        ui.ctx().request_repaint();
    }
    status::show(ui, model);
    let played = matches!(model.playback(), Some(Ok(_)));
    if played {
        // Before the ribbon, whose switch of the findings shows this state.
        open_findings(model, view);
        ribbon::show(ui, model, view);
    }
    let all = ui.available_rect_before_wrap();
    // The ground under the two panes. The view has the room that the listing
    // left at the last draw: while the edge of the listing is dragged, a
    // strip between the two is in no pane for one frame.
    ui.painter().rect_filled(all, 0.0, ui.visuals().panel_fill);
    let most = (all.width() - VIEW_MIN).max(SIDE_MIN);
    let side = view.side.unwrap_or((0.32 * all.width()).clamp(300.0, 460.0)).clamp(SIDE_MIN, most).min(all.width());
    // The view comes before the listing, so that the Tab key reaches its
    // controls before the many lines of the program. Its place is what the
    // listing left at the last draw.
    let middle = all.with_max_x(all.right() - side);
    let mut pane = ui.new_child(UiBuilder::new().id_salt("sim-middle").max_rect(middle));
    pane.set_clip_rect(middle.intersect(ui.clip_rect()));
    if played {
        scene::show(&mut pane, path, model, view);
    } else {
        // No picture: the findings take its place, in full.
        egui::Frame::central_panel(pane.style()).show(&mut pane, |ui| {
            ui.expand_to_include_rect(ui.max_rect());
            if let Some(Err(why)) = model.playback() {
                scene::refused(ui, why);
            }
            findings::show(ui, path, model, view);
        });
    }
    let listing = egui::Panel::right("sim-program").default_size(side).min_size(SIDE_MIN).max_size(most).resizable(true);
    let shown = listing.show(ui, |ui| {
        follow(model, view);
        // The tool list is under the listing. It comes first, so that the Tab
        // key reaches the few tools before the many lines of the program.
        tools::show(ui, model, view);
        program::show(ui, model, view);
    });
    view.side = Some(shown.response.rect.width());
    tools::popup(ui.ctx(), model, view);
}

/// Whether the card of the findings is open over the 3D view. A finding that
/// was selected opens it. At the start, a failed check shows its findings at
/// the first failure; each other result leaves the view free, and the result
/// button has it.
fn open_findings(model: &Model, view: &mut View) {
    if view.to_finding.is_some() {
        view.checks = Some(true);
    }
    if view.checks.is_none() {
        let failed = result_kind(model) == Kind::Fail;
        view.checks = Some(failed);
        if failed {
            view.to_finding = model.findings().iter().position(|f| f.kind == Kind::Fail);
        }
    }
}

/// Bring the playhead's line into view when it changes, unless it is there.
fn follow(model: &Model, view: &mut View) {
    let line = model.playback().and_then(Result::ok).and_then(crate::playback::Playback::line);
    if std::mem::replace(&mut view.played, line) != line
        && view.to_line.is_none()
        && let Some(line) = line
        && !(view.lines.start + 1..view.lines.end.saturating_sub(1)).contains(&(line - 1))
    {
        view.to_line = Some(line);
    }
}

/// The colour of a text in a row: on a selected row, the ink of a
/// selection, since a kind colour or a weak one does not read there.
fn on_row(visuals: &Visuals, selected: bool, colour: Color32) -> Color32 {
    if selected { look::on_selection(visuals) } else { colour }
}

/// Scroll `area` so that `row` of `rows` rows, `pitch` high, is in the middle.
/// The offset stays in range: egui springs an overscroll back over frames.
fn scrolled(area: ScrollArea, ui: &Ui, row: usize, rows: usize, pitch: f32) -> ScrollArea {
    let height = ui.available_height();
    let max = (rows as f32 * pitch - height).max(0.0);
    area.vertical_scroll_offset((row as f32 * pitch - (height - pitch) * 0.5).clamp(0.0, max))
}

/// A length, a feed or an angle: three places at most, with no zero at its
/// end. A feed in inches a minute is not a round number of mm.
fn rounded(value: f64) -> String {
    format!("{value:.3}").trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The name of the file at `path`; `path` itself where it names no file.
fn file_of(path: &str) -> std::borrow::Cow<'_, str> {
    std::path::Path::new(path).file_name().map_or(path.into(), std::ffi::OsStr::to_string_lossy)
}

/// At most `max` characters of `text`, so that a huge line costs a frame little.
fn cut(text: &str, max: usize) -> std::borrow::Cow<'_, str> {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{} [cut]", &text[..end]).into(),
        None => text.into(),
    }
}
