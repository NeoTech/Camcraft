//! The entry point of the read-back: the line cap, the parse and the split of reader errors, the trace, the rules in order, the work cap and the cancel probe.
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761); RS-274/NGC (NISTIR 6556) and ISO 6983 program semantics; fail-closed per the Prime Directive.

use super::coverage::{coverage, CoverOut};
use super::flatten::{match_tol, unit_word, Unit};
use super::matcher::{plan_match, MatchOut};
use super::plan::ExpectedPlan;
use super::report::{Check, Finding, Report, RuleId, Status};
use super::space::quote;
use super::space::{Ctx, Space};
use super::trace::trace;
use crate::types::{GcodeError, ParseOptions};

/// The stock of one operation, work frame, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StockBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// What the caller states about one planned operation, in the order of `ExpectedPlan::ops`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpContext {
    pub stock: Option<StockBox>,
    pub tool_radius: f64,
    /// The tool length offset number (`G43 H`) the operation must cut with; None = unstated, and the
    /// compare is not checked.
    pub length_offset: Option<u32>,
}

/// The deterministic size limit of one read-back. The same program gives the same answer on every host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Program lines read at most; counted before the parse.
    pub max_lines: usize,
    /// Point-to-segment distance tests made at most.
    pub max_work: u64,
}

impl Limits {
    pub const DEFAULT: Self = Self { max_lines: 2_000_000, max_work: 500_000_000 };
}

pub struct CheckInput<'a> {
    pub text: &'a str,
    pub options: &'a ParseOptions,
    /// The unit that the caller asked the post to write.
    pub unit: Unit,
    pub plan: &'a ExpectedPlan,
    pub ops: &'a [OpContext],
    /// Program-frame stroke of X, Y, Z; None = unstated. (Read by a later rule.)
    pub travel: [Option<(f64, f64)>; 3],
    /// The machine's required path tolerance, mm. (Read by a later rule.)
    pub path_tolerance: Option<f64>,
    /// The control blends corners and its tolerance word is read. (Read by a later rule.)
    pub blends: bool,
    pub limits: Limits,
}

/// The cancel probe answered true; no report was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled {
    pub done: usize,
    pub total: usize,
}

/// Read the posted program back and hold it to its plan.
///
/// # Errors
/// [`Cancelled`] when `cancel` answers true; it is asked once for each 4,096 moves of every loop.
pub fn check(input: &CheckInput<'_>, cancel: &dyn Fn() -> bool) -> Result<Report, Cancelled> {
    if input.plan.ops.len() != input.ops.len() {
        return Ok(Report::not_checked("the plan and its operation data do not agree"));
    }
    let lines = count_lines(input.text);
    if lines > input.limits.max_lines {
        let why = format!("the program has {lines} lines; read-back reads at most {}", input.limits.max_lines);
        return Ok(Report::not_checked(&why));
    }
    let prog = match crate::parse_with(input.text, input.options) {
        Ok(p) => p,
        Err(e) => return Ok(unread(&e, input.text)),
    };
    let src: Vec<&str> = input.text.lines().collect();
    let tr = trace(&prog, &src);
    let mut mo = MatchOut::default();
    let tol = match tr.unit {
        Some((read, line)) => {
            if read != input.unit {
                let what = format!("the program is in {}; the post was asked for {}", unit_word(read), unit_word(input.unit));
                mo.findings.push(Finding { rule: RuleId::PlanMatch, line: line.max(1), message: quote(&src, line, &what) });
            }
            match_tol(read).min(match_tol(input.unit))
        }
        None => {
            mo.unjudged = Some("the program states no unit word".to_string());
            match_tol(input.unit).min(match_tol(Unit::Millimeters))
        }
    };
    let space = Space::new(input.plan, input.ops);
    let mut ctx = Ctx { prog: &prog, trace: &tr, lines: &src, tol, work: 0, max_work: input.limits.max_work, cancel };
    plan_match(&mut ctx, &space, &mut mo)?;
    let mut co = CoverOut::default();
    match mo.stopped {
        Some(line) => co.stopped = Some(line),
        None => coverage(&mut ctx, &space, &mo.holes, &mo.hole_moves, &mut co)?,
    }
    let pm = status(mo.findings.is_empty(), mo.stopped.map(|l| ctx.stop_reason(l)).or(mo.unjudged));
    let cv = status(co.findings.is_empty(), co.stopped.map(|l| ctx.stop_reason(l)));
    let mut report = Report { checks: Vec::with_capacity(RuleId::ALL.len()), findings: Vec::new(), more: 0 };
    for rule in RuleId::ALL {
        let st = match rule {
            RuleId::Readable => Status::Pass,
            RuleId::PlanMatch => pm.clone(),
            RuleId::Coverage => cv.clone(),
            RuleId::RapidInStock | RuleId::Clearance | RuleId::TravelLimits | RuleId::PathTolerance => {
                Status::NotChecked("rule not built".to_string())
            }
        };
        report.checks.push(Check { rule, status: st });
    }
    report.findings.extend(mo.findings);
    report.findings.extend(co.findings);
    report.cap();
    Ok(report)
}

/// Fail on a finding; else not checked with the first reason; else pass.
fn status(clean: bool, reason: Option<String>) -> Status {
    match (clean, reason) {
        (false, _) => Status::Fail,
        (true, Some(r)) => Status::NotChecked(r),
        (true, None) => Status::Pass,
    }
}

/// Lines of `text`: its line ends, plus one for a last line with no end. One pass over the bytes.
fn count_lines(text: &str) -> usize {
    let ends = text.bytes().filter(|&b| b == b'\n').count();
    if text.is_empty() || text.ends_with('\n') {
        ends
    } else {
        ends.saturating_add(1)
    }
}

/// The report of a program that does not parse. A word the reader states it does not read makes the
/// whole program not checked; a malformed program fails `readable` on its line.
fn unread(e: &GcodeError, text: &str) -> Report {
    let malformed = |line: usize| {
        let mut r = Report::not_checked("the program does not read back");
        if let Some(c) = r.checks.iter_mut().find(|c| c.rule == RuleId::Readable) {
            c.status = Status::Fail;
        }
        let src = text.lines().nth(line.saturating_sub(1)).map_or_else(Vec::new, |l| vec![l]);
        let what = e.to_string();
        r.findings.push(Finding { rule: RuleId::Readable, line: line.max(1), message: quote(&src, 1, &what) });
        r
    };
    match e {
        GcodeError::UnknownWord { line, word } => {
            Report::not_checked(&format!("line {line}: the reader does not read {word}"))
        }
        GcodeError::UnsupportedCode { line, code, .. } => {
            Report::not_checked(&format!("line {line}: the reader does not read {code}"))
        }
        GcodeError::InvalidOptions { .. } => Report::not_checked(&e.to_string()),
        GcodeError::Syntax { line, .. }
        | GcodeError::MissingUnitMode { line }
        | GcodeError::MissingReferencePosition { line, .. }
        | GcodeError::InvalidArc { line, .. }
        | GcodeError::InvalidCycle { line, .. }
        | GcodeError::InvalidModal { line, .. }
        | GcodeError::OutOfRange { line, .. } => malformed(*line),
        // A G41/G42 program the reader refuses fails `readable`: a refused program never reads as passed.
        GcodeError::CutterComp { line, .. } => malformed(*line),
    }
}
