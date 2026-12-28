//! Flow slice 27 (flow v1 2.8, flow v2 V12): the Post window's "Ready to post" list.
//! Four lines, each with a mark, its subject, one line of facts and at most one
//! button: Operations, Checks, Machine and post, Work zero and tools.
//! A red line lists the Issues rows that hold it, with the same fix buttons as
//! the Issues card. This module only reads: the post hold decides alone
//! (`post_verdict`), and the window's Post button follows the hold, never a
//! line of this list.
//! Provenance: our own design (flow v1/v2 design notes); no vendor material.

use camcraft_app::schema::BetweenSetups;
use camcraft_app::{model, program_entry, setup, setup_mount, tool_numbers, units};
use egui::{Align, Layout, RichText, Ui};
use solidcraft_ui_kit::{CheckStatus, check_status_line};

use super::post_verdict::Verdict;
use crate::egui_app::issues_card::checks::{CheckRow, Verdict as CheckVerdict};
use crate::egui_app::issues_card::rows::{Fix, IssueRow, Level};
use crate::egui_app::post_dialog::PostDialogState;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// The four subjects, in the order of the list.
pub(crate) const OPERATIONS: &str = "Operations";
pub(crate) const CHECKS: &str = "Checks";
pub(crate) const MACHINE: &str = "Machine and post";
pub(crate) const WORK_ZERO: &str = "Work zero and tools";

/// The room kept at the right of the window's body for its scroll bar
/// (the kit window's bar stands over the content).
pub(crate) const SCROLL_ROOM: f32 = 14.0;

/// The width of the subject column ("Work zero and tools" and its mark).
const SUBJECT_W: f32 = 170.0;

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
        Fix::ChooseMachine(_) | Fix::ChoosePost(_) | Fix::SetRetract(_) | Fix::SetSeparation(_) => MACHINE,
        Fix::ChooseOffset(_) | Fix::ToolLibrary(_) | Fix::CheckStock(_) | Fix::ShowStockSource(_) => WORK_ZERO,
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

/// The machine of the setup `ctx` and its post. A setup without a machine, and a post
/// that is not for the machine, ask for a look; they are red only through their rows.
fn machine_line(state: &State, ctx: Option<&str>) -> Line {
    let w = &state.world;
    let mount = setup_mount::machine_of(w, ctx);
    let post = camcraft_app::posting::post_ref_label(&setup_mount::post_of(w, ctx)).replace(" (built-in)", "");
    let none = mount.1.is_none() && mount.0.is_empty();
    let misfit = crate::machine_modes::post_mismatch(w).map(|(_, kind)| format!(" - not for {}", kind.label()));
    let machine = if none { "Choose a machine".to_owned() } else { setup_mount::machine_label(&mount) };
    Line {
        subject: MACHINE,
        status: if none || misfit.is_some() { CheckStatus::Warning } else { CheckStatus::Ok },
        facts: format!("{machine} \u{b7} {post}{}", misfit.unwrap_or_default()),
        button: Some(("Change\u{2026}", Fix::ChooseMachine(ctx.unwrap_or_default().to_owned()))),
        rows: Vec::new(),
    }
}

/// The work zero of the setup `ctx`, where it is, and how many tools the setup uses.
fn zero_line(state: &State, ctx: Option<&str>) -> Line {
    let (w, u) = (&state.world, state.units());
    let offset = setup::wcs_name(w, ctx);
    let placed = setup::wcs_entity(w, ctx).is_some();
    let place = if placed {
        crate::stock_corner_cache::origin_words(state, ctx, u, &|v| units::len(v, u, 2))
    } else {
        "not placed".to_owned()
    };
    let mine = setup::effective(w, ctx);
    let used = setup::operation_order(w).into_iter().filter_map(|(_, e)| model::operation_of(w, &e));
    let mut tools: Vec<String> = used.filter(|op| !op.suppressed && setup::effective(w, op.setup.as_deref()) == mine).map(|op| op.tool).filter(|t| !t.is_empty()).collect();
    tools.sort();
    tools.dedup();
    let clash = tool_numbers::clash(w, &tools);
    let count = match tools.len() {
        0 => "no tools used yet".to_owned(),
        1 => "1 tool".to_owned(),
        n => format!("{n} tools"),
    };
    let same = if clash.is_some() { ", two with one number" } else { "" };
    let setup = ctx.unwrap_or_default().to_owned();
    Line {
        subject: WORK_ZERO,
        status: if placed && clash.is_none() && !tools.is_empty() { CheckStatus::Ok } else { CheckStatus::Warning },
        facts: format!("{offset} \u{b7} {place} \u{b7} {count}{same}"),
        button: (!placed).then_some(("Set work zero", Fix::ChooseOffset(setup))),
        rows: Vec::new(),
    }
}

/// The lines for the setup `ctx` under the hold's verdict `v`.
pub(crate) fn lines(state: &State, ctx: Option<&str>, v: &Verdict, checks: &[CheckRow]) -> Vec<Line> {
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
        machine_line(state, ctx),
        zero_line(state, ctx),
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
            // Each line with a "!" is named while the names fit the two lines of the footer.
            let look = match look.len() {
                0 => String::new(),
                n if n > 2 => format!(" {n} lines above to look at."),
                _ => format!(" To look at: {}.", look.join(", ")),
            };
            (CheckStatus::Warning, format!("Ready to post{missed}.{look}"))
        }
        _ => (CheckStatus::Ok, "Ready to post.".to_owned()),
    }
}

/// The words of the button of [`split_offer`].
pub(crate) const SPLIT: &str = "Write one file per setup";

/// A control that holds one setup in a program refuses a job of two setups, and the
/// setups of an older job can disagree on "Between setups": the choice that posts it is
/// one click here. It changes the window's draft, as the row "Between setups" does; Post
/// and Apply write it on every setup of the job.
fn split_offer(ui: &mut Ui, dlg: &mut PostDialogState, line: &Line) {
    let split = BetweenSetups::FilePerSetup;
    let named = line.rows.iter().any(|r| r.cause.contains(split.label()) || r.cause.contains("between setups)"));
    if !named || dlg.options.between_setups == split {
        return;
    }
    ui.indent("post-ready-split", |ui| {
        if crate::egui_app::layout::kit_button(ui, true, false, SPLIT).on_hover_text("Sets Between setups to One file per setup").clicked() {
            dlg.options.between_setups = split;
            dlg.options.per_op = false;
        }
    });
}

/// The list: one line each, the rows of a red line under it. A click on a
/// button runs its fix as the Issues card does.
pub(crate) fn show(ui: &mut Ui, state: &mut State, dlg: &mut PostDialogState, lines: &[Line]) {
    super::retract_row::on_page(ui.ctx(), state.doc_version);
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
            split_offer(ui, dlg, line);
        }
    }
    if let Some(fix) = asked {
        // The Checks tab is in the Issues card: unfold the card too.
        if fix == Fix::ShowChecks {
            state.issues_view.ask("");
        }
        // The row is in this window, further down.
        if matches!(fix, Fix::SetRetract(_)) {
            return super::retract_row::ask(ui.ctx(), state.doc_version);
        }
        crate::egui_app::issues_card::run_fix(ui.ctx(), state, fix);
    }
}
