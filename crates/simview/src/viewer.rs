//! What the window of `camcraft-sim` shows (#2587), with no UI: the NC
//! lines, the findings of `check`, which lines they mark and what is
//! selected. NC lines are 1-based and split as the G-code reader splits
//! them (`str::lines`).
//! Provenance: our own model over our own report.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::check::args::Args;
use crate::check::report::{Finding, Kind, NcLines, Report};
use crate::check::{judge, read_inputs};
use crate::play_seed::{PlaySeed, seed_of};
use crate::playback::Playback;

mod job;
mod tools;
pub use job::{Job, State};
pub use tools::{Band, End, Part, ToolRow};

/// The mark of one NC line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    /// The worst kind of the findings that name the line.
    pub kind: Kind,
    /// The first finding of that kind: what a click on the line selects.
    pub finding: usize,
}

/// The names that the caller stated (#9456). The window shows them; no
/// check reads them from here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stated {
    /// The dialect of `--dialect`, else the file name of the post.
    pub control: Option<String>,
    /// The file name of the machine file.
    pub machine: Option<String>,
}

/// The last part of `path`, or all of it when it has none.
fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map_or_else(|| path.to_owned(), |name| name.to_string_lossy().into_owned())
}

impl Stated {
    #[must_use]
    pub fn of(a: &Args) -> Self {
        Self { control: a.dialect.clone().or_else(|| a.post.as_deref().map(file_name)), machine: a.machine.as_deref().map(file_name) }
    }
}

/// A checked program.
#[derive(Debug)]
pub struct Model {
    lines: Vec<String>,
    /// The characters of the longest line, a tab as 4.
    width: usize,
    /// The characters of the longest mark word; 0 when no line is marked.
    mark_chars: usize,
    stated: Stated,
    findings: Vec<Finding>,
    withheld: Vec<(String, usize)>,
    exit_code: u8,
    verdict: String,
    fail_count: usize,
    not_judged_count: usize,
    marks: BTreeMap<usize, Mark>,
    selected: Option<usize>,
    selected_line: Option<usize>,
    /// The 3D playback, or why there is none; `None` for a model that was
    /// given no play seed.
    playback: Option<Result<Box<Playback>, String>>,
    /// The tools that the caller or the job stated, by T number; none for a
    /// model made with no command line.
    tools: Vec<ToolRow>,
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
            mark_chars: marks.values().map(|m| m.kind.label().trim_end().len()).max().unwrap_or(0),
            stated: Stated::default(),
            findings: report.findings().to_vec(),
            withheld: report.withheld().to_vec(),
            exit_code: report.exit_code(),
            verdict,
            marks,
            selected: None,
            selected_line: None,
            playback: None,
            tools: Vec::new(),
        }
    }

    /// The tools of the run, by T number, as the checks read them (#9456).
    #[must_use]
    pub fn tools(&self) -> &[ToolRow] {
        &self.tools
    }

    /// Play `seed`, or show why it was refused.
    pub fn set_seed(&mut self, seed: Result<PlaySeed, String>) {
        self.playback = Some(seed.map(|s| Box::new(Playback::new(s))));
    }

    #[must_use]
    pub fn playback(&self) -> Option<Result<&Playback, &str>> {
        self.playback.as_ref().map(|p| p.as_deref().map_err(String::as_str))
    }

    pub fn playback_mut(&mut self) -> Option<&mut Playback> {
        self.playback.as_mut()?.as_deref_mut().ok()
    }

    fn seek(&mut self, line: Option<usize>) {
        if let Some(playback) = self.playback_mut() {
            playback.seek_line(line);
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

    /// The characters of the longest word that marks a line (`NOT JUDGED`);
    /// 0 when no line is marked.
    #[must_use]
    pub fn mark_chars(&self) -> usize {
        self.mark_chars
    }

    /// The names that the caller stated; none for a model made with no
    /// command line.
    #[must_use]
    pub fn stated(&self) -> &Stated {
        &self.stated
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

    /// Select a finding and take the playhead to its line. Returns the
    /// line to scroll to, if it has one.
    pub fn select_finding(&mut self, finding: usize) -> Option<usize> {
        if finding >= self.findings.len() {
            return None;
        }
        self.selected = Some(finding);
        self.selected_line = self.target(finding);
        self.seek(self.selected_line);
        self.selected_line
    }

    /// Select a marked line and its finding; an unmarked line does nothing.
    /// Returns the finding.
    pub fn select_line(&mut self, line: usize) -> Option<usize> {
        let mark = self.mark(line)?;
        self.selected = Some(mark.finding);
        self.selected_line = Some(line);
        self.seek(Some(line));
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

/// [`load`] with the check given. `judge` and the play seed read the file
/// themselves, so the text is read before and after both: the lines shown
/// are the lines judged and played.
///
/// # Errors
/// As [`load`].
pub fn load_with(a: &Args, check: impl FnOnce(&Args) -> Result<Report, String>) -> Result<Model, String> {
    let before = std::fs::read_to_string(&a.program);
    let report = check(a)?;
    // One read of the inputs gives the tool list and the play seed.
    let read = || match read_inputs(a) {
        Ok(inputs) => (tools::rows(a, &inputs), seed_of(a, inputs)),
        Err(why) => (Vec::new(), Err(why)),
    };
    let stopped = || (Vec::new(), Err("the play seed stopped with an internal error".to_owned()));
    let (tools, played) = catch_unwind(AssertUnwindSafe(read)).unwrap_or_else(|_| stopped());
    match (before, std::fs::read_to_string(&a.program)) {
        (Ok(text), Ok(after)) if text == after => {
            let mut model = Model::new(&text, &report);
            model.set_seed(played);
            model.tools = tools;
            model.stated = Stated::of(a);
            Ok(model)
        }
        _ => Err(format!("{} changed while it was checked: start the check again", a.program)),
    }
}
