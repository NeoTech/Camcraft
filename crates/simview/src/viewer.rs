//! What the window of `camcraft-sim` shows (#2587), with no UI: the NC
//! lines, the findings of `check`, which lines they mark and what is
//! selected. NC lines are 1-based and split as the G-code reader splits
//! them (`str::lines`).
//! Provenance: our own model over our own report.

use std::collections::BTreeMap;

use crate::check::args::Args;
use crate::check::judge;
use crate::check::report::{Finding, Kind, NcLines, Report};

mod job;
pub use job::{Job, State};

/// The mark of one NC line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    /// The worst kind of the findings that name the line.
    pub kind: Kind,
    /// The first finding of that kind: what a click on the line selects.
    pub finding: usize,
}

/// A checked program.
#[derive(Debug)]
pub struct Model {
    lines: Vec<String>,
    /// The characters of the longest line, a tab as 4.
    width: usize,
    findings: Vec<Finding>,
    withheld: Vec<(String, usize)>,
    exit_code: u8,
    verdict: String,
    fail_count: usize,
    not_judged_count: usize,
    marks: BTreeMap<usize, Mark>,
    selected: Option<usize>,
    selected_line: Option<usize>,
}

fn rank(kind: Kind) -> u8 {
    match kind {
        Kind::Fail => 3,
        Kind::NotJudged => 2,
        Kind::Note => 1,
        Kind::Pass => 0,
    }
}

impl Model {
    /// The model of the program `text` and the report of its check.
    #[must_use]
    pub fn new(text: &str, report: &Report) -> Self {
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let count = lines.len();
        let width = lines.iter().map(|l| l.chars().map(|c| if c == '\t' { 4 } else { 1 }).sum()).max().unwrap_or(0);
        let mut marks = BTreeMap::<usize, Mark>::new();
        for (finding, f) in report.findings().iter().enumerate() {
            let mut mark = |line: usize| {
                if !(1..=count).contains(&line) {
                    return;
                }
                let m = marks.entry(line).or_insert(Mark { kind: f.kind, finding });
                if rank(f.kind) > rank(m.kind) {
                    *m = Mark { kind: f.kind, finding };
                }
            };
            match &f.lines {
                Some(NcLines::One(l)) => mark(*l),
                Some(NcLines::Block(a, b)) => (*a..=(*b).min(count)).for_each(mark),
                Some(NcLines::List(v)) => v.iter().copied().for_each(mark),
                None => {}
            }
        }
        // The check's own result line. The text report names what did not run
        // above that line; a window lists it elsewhere.
        let verdict = report.text().lines().next_back().unwrap_or_default().replace("is named above", "is named in the list");
        let count_of = |kind| report.findings().iter().filter(|f| f.kind == kind).count();
        Self {
            fail_count: count_of(Kind::Fail),
            not_judged_count: count_of(Kind::NotJudged),
            lines,
            width,
            findings: report.findings().to_vec(),
            withheld: report.withheld().to_vec(),
            exit_code: report.exit_code(),
            verdict,
            marks,
            selected: None,
            selected_line: None,
        }
    }

    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    #[must_use]
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// As [`Report::withheld`]: these failures mark no line.
    #[must_use]
    pub fn withheld(&self) -> &[(String, usize)] {
        &self.withheld
    }

    /// As [`Report::exit_code`].
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        self.exit_code
    }

    /// The result line of the text report, worded for a window.
    #[must_use]
    pub fn verdict(&self) -> &str {
        &self.verdict
    }

    /// The FAIL findings listed; [`Model::withheld`] has the rest.
    #[must_use]
    pub fn fail_count(&self) -> usize {
        self.fail_count
    }

    #[must_use]
    pub fn not_judged_count(&self) -> usize {
        self.not_judged_count
    }

    #[must_use]
    pub fn mark(&self, line: usize) -> Option<Mark> {
        self.marks.get(&line).copied()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    #[must_use]
    pub fn selected_line(&self) -> Option<usize> {
        self.selected_line
    }

    /// The line that a finding jumps to: the first it names, when the
    /// program has that line.
    #[must_use]
    pub fn target(&self, finding: usize) -> Option<usize> {
        let line = self.findings.get(finding)?.lines.as_ref()?.first()?;
        (1..=self.lines.len()).contains(&line).then_some(line)
    }

    /// Select a finding. Returns the line to scroll to, if it has one.
    pub fn select_finding(&mut self, finding: usize) -> Option<usize> {
        if finding >= self.findings.len() {
            return None;
        }
        self.selected = Some(finding);
        self.selected_line = self.target(finding);
        self.selected_line
    }

    /// Select a marked line and its finding; an unmarked line does nothing.
    /// Returns the finding.
    pub fn select_line(&mut self, line: usize) -> Option<usize> {
        let mark = self.mark(line)?;
        self.selected = Some(mark.finding);
        self.selected_line = Some(line);
        Some(mark.finding)
    }
}

/// Check the program of `a` and read its text.
///
/// # Errors
/// The bad input of `judge`, or a program file that changed during the check.
pub fn load(a: &Args) -> Result<Model, String> {
    load_with(a, judge)
}

/// [`load`] with the check given. `judge` reads the file itself, so the
/// text is read before and after it: the lines shown are the lines judged.
///
/// # Errors
/// As [`load`].
pub fn load_with(a: &Args, check: impl FnOnce(&Args) -> Result<Report, String>) -> Result<Model, String> {
    let before = std::fs::read_to_string(&a.program);
    let report = check(a)?;
    match (before, std::fs::read_to_string(&a.program)) {
        (Ok(text), Ok(after)) if text == after => Ok(Model::new(&text, &report)),
        _ => Err(format!("{} changed while it was checked: start the check again", a.program)),
    }
}
