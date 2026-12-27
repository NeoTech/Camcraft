//! Flow slice 27 (flow v1 2.8, flow v2 V12), the part that this tree can hold:
//! the Post window's "Ready to post" list. Two lines, each with a mark, its
//! subject, one line of facts and at most one button: Operations and Checks.
//! A red line lists the Issues rows that hold it, with the same fix buttons as
//! the Issues card. This module only reads: the post hold decides alone
//! (`post_verdict`), and the window's Post button follows the hold, never a
//! line of this list. The lines for the machine, the work zero and the tools
//! wait for the setup checklist.
//! Provenance: our own design (flow v1/v2 design notes); no vendor material.

use camcraft_app::{model, program_entry};
use egui::{Align, Layout, RichText, Ui};
use solidcraft_ui_kit::{CheckStatus, check_status_line};

use super::post_verdict::Verdict;
use crate::egui_app::issues_card::checks::{CheckRow, Verdict as CheckVerdict};
use crate::egui_app::issues_card::rows::{Fix, IssueRow, Level};
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// The two subjects, in the order of the list.
pub(crate) const OPERATIONS: &str = "Operations";
pub(crate) const CHECKS: &str = "Checks";

/// The room kept at the right of the window's body for its scroll bar
/// (the kit window's bar stands over the content).
pub(crate) const SCROLL_ROOM: f32 = 14.0;

/// The width of the subject column.
const SUBJECT_W: f32 = 110.0;

/// One line of the list.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub(crate) subject: &'static str,
    pub(crate) status: CheckStatus,
    pub(crate) facts: String,
    /// The one button of the line: its words and the fix it runs.
    pub(crate) button: Option<(&'static str, Fix)>,
    /// The Issues rows that hold this line (shown while it is red).
    pub(crate) rows: Vec<IssueRow>,
}

/// Whether the hold refuses the program: then the window's Post is off.
pub(crate) fn holds(v: &Verdict) -> bool {
    matches!(v, Verdict::Failed { .. } | Verdict::NotRun { .. })
}

/// The line of the list that an Issues row belongs to.
fn subject_of(fix: &Fix) -> &'static str {
    match fix {
        Fix::ShowChecks | Fix::ShowFixture(_) => CHECKS,
        _ => OPERATIONS,
    }
}

/// A row that holds the post, or that the hold waits for (a stale path).
fn holding(r: &IssueRow) -> bool {
    r.say.stops || matches!(r.level, Level::Failed | Level::Stale)
}

/// The counts of the program's operations, in state words.
fn op_facts(state: &State) -> String {
    let w = &state.world;
    let (mut ready, mut refused, mut stale, mut suppressed) = (0, 0, 0, 0);
    for (_, e) in program_entry::sequence(w) {
        if !model::is_operation(w, &e) || program_entry::is_entry(w, &e) {
            continue;
        }
        match OperationState::read(state, &e).word {
            Word::UpToDate | Word::Review | Word::Incomplete => ready += 1,
            Word::Suppressed => suppressed += 1,
            Word::Never | Word::Stale => stale += 1,
            Word::Blocked | Word::Failed | Word::PostRefused => refused += 1,
        }
    }
    let mut parts = vec![format!("{ready} ready")];
    for (n, word) in [(refused, "refused"), (stale, "not generated"), (suppressed, "suppressed")] {
        if n > 0 {
            parts.push(format!("{n} {word}"));
        }
    }
    parts.join(" \u{b7} ")
}

/// The checks in one line: "Collision passed · Machine travel passed · ...".
fn check_facts(checks: &[CheckRow], confirmed: bool) -> (CheckStatus, String) {
    let words = |c: &CheckRow| {
        if c.verdict == CheckVerdict::DidNotRun {
            format!("{} did not run. {}", c.check.title(), c.cause)
        } else {
            let word = if !confirmed && c.verdict == CheckVerdict::Passed { "not confirmed" } else { c.verdict.word() };
            format!("{} {word}", c.check.title())
        }
    };
    let facts = checks.iter().map(words).collect::<Vec<_>>().join(" \u{b7} ");
    let status = if checks.iter().any(|c| c.verdict == CheckVerdict::Failed) {
        CheckStatus::Error
    } else if !confirmed || checks.iter().any(|c| matches!(c.verdict, CheckVerdict::DidNotRun | CheckVerdict::Partial)) {
        CheckStatus::Warning
    } else {
        CheckStatus::Ok
    };
    (status, facts)
}

/// The lines under the hold's verdict `v`.
pub(crate) fn lines(state: &State, v: &Verdict, checks: &[CheckRow]) -> Vec<Line> {
    let all = crate::egui_app::issues_card::rows::collect(state);
    // #7037: nothing reads "passed" while the hold has not judged the program.
    let (check_status, checks_line) = match v {
        Verdict::Checking => (CheckStatus::Warning, "checking\u{2026}".to_owned()),
        Verdict::Unapplied => (CheckStatus::Warning, "apply the changes to check them".to_owned()),
        _ => check_facts(checks, matches!(v, Verdict::Passed)),
    };
    let mut out = vec![
        Line { subject: OPERATIONS, status: CheckStatus::Ok, facts: op_facts(state), button: None, rows: Vec::new() },
        Line {
            subject: CHECKS,
            status: check_status,
            facts: checks_line,
            button: (check_status != CheckStatus::Ok && !matches!(v, Verdict::Checking | Verdict::Unapplied)).then_some(("Show checks", Fix::ShowChecks)),
            rows: Vec::new(),
        },
    ];
    for r in all.into_iter().filter(holding) {
        let subject = subject_of(&r.fix);
        if let Some(line) = out.iter_mut().find(|l| l.subject == subject) {
            line.status = CheckStatus::Error;
            line.rows.push(r);
        }
    }
    // The hold refuses with no row to show: the Operations line says so, so
    // the list is never green while Post is off.
    if holds(v) && !out.iter().any(|l| l.status == CheckStatus::Error) {
        out[0].status = CheckStatus::Error;
        if let Some(c) = v.count() {
            out[0].facts = format!("{} \u{b7} {c}", out[0].facts);
        }
    }
    out
}

/// The footer's status line: what Post does now, or what holds it.
pub(crate) fn footer_line(lines: &[Line], v: &Verdict) -> (CheckStatus, String) {
    let ops: std::collections::BTreeSet<&str> = lines.iter().flat_map(|l| l.rows.iter()).filter_map(IssueRow::operation).collect();
    let red = lines.iter().filter(|l| l.status == CheckStatus::Error).count();
    let look: Vec<&str> = lines.iter().filter(|l| l.status == CheckStatus::Warning).map(|l| l.subject).collect();
    match v {
        _ if holds(v) && !ops.is_empty() => {
            let n = ops.len();
            let it = if n == 1 { "operation holds it" } else { "operations hold it" };
            (CheckStatus::Error, format!("Post is off: {n} {it}. Fix it, or suppress it to post the rest."))
        }
        _ if holds(v) => (CheckStatus::Error, format!("Post is off: {} {} it.", red.max(1), if red > 1 { "lines hold" } else { "line holds" })),
        Verdict::Checking => (CheckStatus::Warning, "Checking the program\u{2026}".to_owned()),
        Verdict::Unapplied => (CheckStatus::Warning, "Post applies your changes, then checks the program.".to_owned()),
        // A partial check is always said.
        _ if !look.is_empty() || matches!(v, Verdict::Partial { .. }) => {
            let missed = match v {
                Verdict::Partial { checks } => format!(": {checks} {} not run", if *checks == 1 { "check did" } else { "checks did" }),
                _ => String::new(),
            };
            let look = if look.is_empty() { String::new() } else { format!(" To look at: {}.", look.join(", ")) };
            (CheckStatus::Warning, format!("Ready to post{missed}.{look}"))
        }
        _ => (CheckStatus::Ok, "Ready to post.".to_owned()),
    }
}

/// The list: one line each, the rows of a red line under it. A click on a
/// button runs its fix as the Issues card does.
pub(crate) fn show(ui: &mut Ui, state: &mut State, lines: &[Line]) {
    let mut asked: Option<Fix> = None;
    let dim = ui.visuals().weak_text_color();
    for line in lines {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some((label, fix)) = &line.button
                    && crate::egui_app::layout::kit_button(ui, true, false, *label).clicked()
                {
                    asked = Some(fix.clone());
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    // The facts of every line start at one x (the subject column).
                    let left = ui.cursor().min.x;
                    check_status_line(ui, &format!("camcraft:post:ready:{}", line.subject), line.subject, line.status);
                    ui.add_space((left + SUBJECT_W - ui.cursor().min.x).max(0.0));
                    // Nothing is cut at 1366 x 768: a long fact line wraps.
                    ui.add(egui::Label::new(RichText::new(line.facts.as_str()).color(dim)).wrap());
                });
            });
        });
        if line.status == CheckStatus::Error {
            for row in &line.rows {
                ui.indent(("post-ready-row", line.subject), |ui| {
                    let (clicked, _) = crate::egui_app::issues_card::draw_row(ui, state, row, &mut asked);
                    if clicked {
                        asked = Some(row.fix.clone());
                    }
                });
            }
        }
    }
    if let Some(fix) = asked {
        // The Checks tab is in the Issues card: unfold the card too.
        if fix == Fix::ShowChecks {
            state.issues_view.ask("");
        }
        crate::egui_app::issues_card::run_fix(ui.ctx(), state, fix);
    }
}
