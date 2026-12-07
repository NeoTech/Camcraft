//! The Issues card (#5503, revD slice 10): the bottom card under the view.
//! Its tab row has the Issues tab with the count of open issues (the Jobs
//! and Checks tabs of #5504 take the next places in `CardTab`). The Issues
//! tab lists one row for each open issue (`rows`): the level as a glyph and
//! a word, the cause in one sentence, and one fix button that runs an
//! existing command or opens the page that fixes the cause. Folded, the
//! card is the Issues pill (`workspace::issues_fold`).
//! A row never softens a refusal: a post that the gate refuses shows as
//! "failed" in the error ink, and only the gate itself lifts it.
//! Provenance: our own code, specced from the revD mockups of 2026-11-29
//! (our design notes); no HSMWorks material involved.

pub(crate) mod rows;

use egui::{Align, Layout, RichText, Ui};

use crate::actions;
use crate::egui_app::colorvision;
use crate::egui_app::theme::Tokens;
use crate::state::{CommandKind, SetupPage, State, UiTarget};
use rows::{Counts, Fix, IssueRow, Level};

/// The tabs of the card. #5504 adds Jobs and Checks here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardTab {
    Issues,
}

impl CardTab {
    const ALL: [CardTab; 1] = [CardTab::Issues];

    /// The tab's words, with its count.
    fn label(self, issues: usize) -> String {
        match self {
            CardTab::Issues => format!("Issues {issues}"),
        }
    }
}

/// The space round one row's text, so a row reads as one band.
const ROW_MARGIN: i8 = 4;
/// How much of the error ink a failed row's band keeps (as the status
/// strip's alert band, #192).
const FAILED_BAND: f32 = 0.16;

/// Draw the card's body: the tab row, then the rows of the open tab.
pub(crate) fn draw(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    let rows = rows::collect(state);
    let counts = Counts::from_rows(&rows);
    ui.horizontal(|ui| {
        for tab in CardTab::ALL {
            // One tab today: always the open one.
            let _ = ui.selectable_label(true, tab.label(counts.total()));
        }
    });
    ui.separator();
    if rows.is_empty() {
        ui.label(RichText::new("No open issues.").color(pal.text_dim));
        return;
    }
    let mut asked = None;
    // #5887: the row the card was opened at is marked, and scrolled to once.
    let marked = state.issues_view.selected.clone();
    let mut scrolled = false;
    for row in &rows {
        let mark = row.operation().is_some() && row.operation() == marked.as_deref() && row.level == Level::Failed;
        let (clicked, rect) = draw_row(ui, state, pal, row, mark);
        if mark && state.issues_view.scroll {
            ui.scroll_to_rect(rect, Some(Align::Center));
            scrolled = true;
        }
        if clicked {
            asked = Some(row.fix.clone());
        }
    }
    if scrolled {
        state.issues_view.scroll = false;
    }
    if let Some(fix) = asked {
        apply(state, fix);
    }
}

/// One row: glyph and level word, the cause, the fix button at the right.
/// Returns whether the fix button was clicked, and the row's rectangle.
fn draw_row(ui: &mut Ui, state: &State, pal: &Tokens, row: &IssueRow, marked: bool) -> (bool, egui::Rect) {
    let inks = colorvision::text_inks(ui, &state.world);
    let ink = match row.level {
        Level::Failed => inks.error,
        Level::Stale | Level::Review => inks.warn,
        Level::Note => pal.text_dim,
    };
    let fill = if row.level == Level::Failed { ink.gamma_multiply(FAILED_BAND) } else { egui::Color32::TRANSPARENT };
    let mut clicked = false;
    let edge = if marked { egui::Stroke::new(1.0, pal.accent) } else { egui::Stroke::NONE };
    let shown = egui::Frame::new().fill(fill).stroke(edge).inner_margin(egui::Margin::same(ROW_MARGIN)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // One row high, as the status strip: the button first at the right,
        // so a long cause never pushes it out of the card.
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = ui.button(row.fix.label()).on_hover_text(hover(&row.fix));
                clicked = button.clicked();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{} {}", row.level.glyph(), row.level.word())).color(ink).strong());
                    // A failed row is never cut: its whole cause wraps.
                    // Other rows keep one line, the whole cause on hover.
                    let cause = egui::Label::new(RichText::new(row.cause.as_str()).color(pal.text));
                    let cause = if row.level == Level::Failed { cause.wrap() } else { cause.truncate() };
                    ui.add(cause).on_hover_text(row.cause.as_str());
                });
            });
        });
    });
    (clicked, shown.response.rect)
}

/// What a fix button does, for its tooltip.
fn hover(fix: &Fix) -> String {
    match fix {
        Fix::Regenerate(n) => format!("Generate {n} again"),
        Fix::ChooseTool(n) => format!("Open {n} to choose its tool"),
        Fix::Open(n) => format!("Open {n}"),
        Fix::ChooseMachine(_) => "Open the setup's Machine page".to_owned(),
        Fix::ShowRefusal => "Show the Post refused window".to_owned(),
    }
}

/// Run a row's fix: an existing command, or the page of the cause.
pub(crate) fn apply(state: &mut State, fix: Fix) {
    match fix {
        Fix::Regenerate(name) => state.generate_operation(&name),
        Fix::ChooseTool(name) | Fix::Open(name) => {
            actions::target(state, UiTarget::Operation(name.clone()));
            state.pending.push_back(CommandKind::Select(Some(name)));
        }
        Fix::ChooseMachine(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Machine)),
        Fix::ShowRefusal => {
            if let Some(refusal) = state.post_refusal.as_mut() {
                refusal.recall();
            }
        }
    }
}
