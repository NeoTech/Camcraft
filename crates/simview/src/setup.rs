//! The setup page of the window (#2587), with no UI: what the user typed or
//! chose, and the arguments of `camcraft-sim check` that it makes. Each
//! length is text in mm until then, so a value that is not a number is named
//! by its field and never read as another value. `check::args::parse` reads
//! the arguments, so the page has no rules of its own beyond "is stated".
//! Provenance: our own form model over our own command line.

use camcraft_gcode::DReading;

use crate::check::args::{parse, Args, Parsed, ToolSpec};
use crate::check::job;

mod project;
pub use project::ProjectRead;

/// The letters of three lengths in a row.
pub const XYZ: [&str; 3] = ["X", "Y", "Z"];

/// One tool of the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolRow {
    pub number: String,
    pub diameter: String,
    pub ball: bool,
    pub probe: bool,
    pub flute: String,
    /// Diameter, length.
    pub shank: [String; 2],
    /// Diameter, length.
    pub holder: [String; 2],
    /// Whether the tool has an edge at its centre; `None`: not stated.
    pub center_cut: Option<bool>,
}

/// The A axis of the machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rotary {
    #[default]
    None,
    /// An A word alone on its block turns the part.
    Indexed,
    /// A also turns while the tool moves (#2224).
    Continuous,
}

/// The setup page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    pub program: String,
    /// The stock, tools, fixtures and work offset come from `project`.
    pub from_project: bool,
    /// A `.cc` or `.camproj` project, or a sim job directory.
    pub project: String,
    pub project_setup: String,
    pub machine: String,
    pub post: String,
    /// A name of `check::inputs::DIALECTS`; empty: the post gives it.
    pub dialect: String,
    /// x0, y0, z0, x1, y1, z1
    pub stock: [String; 6],
    pub tools: Vec<ToolRow>,
    /// The machine positions of G54 to G59.
    pub wcs: [[String; 3]; 6],
    pub fixtures: Vec<[String; 6]>,
    pub start: [String; 3],
    pub cell: String,
    pub passive_m: String,
    pub rotary: Rotary,
    pub reversed: bool,
    pub comp: Option<DReading>,
}

/// A stated length as text that reads back to the same number.
fn texts<const N: usize>(v: &[f64; N]) -> [String; N] {
    std::array::from_fn(|i| v[i].to_string())
}

fn blank<S: AsRef<str>>(fields: &[S]) -> bool {
    fields.iter().all(|f| f.as_ref().trim().is_empty())
}

/// The fields as `sep`-joined numbers. Each field that is not a finite number
/// is named in `problems`, and the result is then `None`.
fn joined<S: AsRef<str>>(what: &str, names: &[&str], fields: &[S], sep: &str, problems: &mut Vec<String>) -> Option<String> {
    let mut good = Vec::new();
    for (name, field) in names.iter().zip(fields) {
        let field = field.as_ref().trim();
        match field.parse::<f64>() {
            Ok(v) if v.is_finite() => good.push(field),
            _ if field.is_empty() => problems.push(format!("{what}: {name} is empty")),
            _ => problems.push(format!("{what}: {name} is not a number: {field:?}")),
        }
    }
    (good.len() == fields.len()).then(|| good.join(sep))
}

const BOX: [&str; 6] = ["X from", "Y from", "Z from", "X to", "Y to", "Z to"];
const BAND: [&str; 2] = ["diameter", "length"];

impl ToolRow {
    /// A row with a T number and no size: the size is never guessed.
    #[must_use]
    pub fn numbered(n: u32) -> Self {
        Self { number: n.to_string(), ..Self::default() }
    }

    fn of(n: u32, t: &ToolSpec) -> Self {
        let band = |b: Option<(f64, f64)>| b.map_or_else(Default::default, |(d, l)| texts(&[d, l]));
        Self {
            number: n.to_string(),
            diameter: t.diameter.to_string(),
            ball: t.ball,
            probe: t.probe,
            flute: t.flute.map_or_else(String::new, |f| f.to_string()),
            shank: band(t.shank),
            holder: band(t.holder),
            // The parser states it for a ball itself.
            center_cut: t.center_cut.filter(|c| !(t.ball && *c)),
        }
    }

    /// The item of the T map, such as `T3=8:flute=20`.
    fn item(&self, row: usize, problems: &mut Vec<String>) -> Option<String> {
        let number = self.number.trim().trim_start_matches(['T', 't']);
        if number.parse::<u32>().is_err() {
            problems.push(format!("Tools, row {}: the T number is not a whole number: {:?}", row + 1, self.number));
            return None;
        }
        let name = format!("Tool T{number}");
        let mut item = format!("T{number}={}", joined(&name, &["diameter"], &[&self.diameter], ",", problems)?);
        for (word, stated) in [
            ("ball", self.ball),
            ("probe", self.probe),
            ("center-cut", self.center_cut == Some(true)),
            ("no-center-cut", self.center_cut == Some(false)),
        ] {
            if stated {
                item += &format!(":{word}");
            }
        }
        if !blank(&[&self.flute]) {
            item += &format!(":flute={}", joined(&name, &["flute length"], &[&self.flute], ",", problems)?);
        }
        for (word, band) in [("shank", &self.shank), ("holder", &self.holder)] {
            if !blank(band) {
                item += &format!(":{word}={}", joined(&format!("{name}, {word}"), &BAND, band, "x", problems)?);
            }
        }
        Some(item)
    }
}

impl Setup {
    /// The page that makes the arguments `a`.
    #[must_use]
    pub fn of(a: &Args) -> Self {
        let mut wcs: [[String; 3]; 6] = Default::default();
        for (n, at) in &a.wcs {
            if let Some(row) = usize::from(*n).checked_sub(1).and_then(|i| wcs.get_mut(i)) {
                *row = texts(at);
            }
        }
        let own = |s: &Option<String>| s.clone().unwrap_or_default();
        Self {
            program: a.program.clone(),
            from_project: a.job.is_some(),
            project: own(&a.job),
            project_setup: own(&a.setup),
            machine: own(&a.machine),
            post: own(&a.post),
            dialect: own(&a.dialect),
            stock: if a.job.is_some() { Default::default() } else { texts(&a.stock) },
            tools: a.tools.iter().map(|(n, t)| ToolRow::of(*n, t)).collect(),
            wcs,
            fixtures: a.fixtures.iter().map(texts).collect(),
            start: a.start.as_ref().map_or_else(Default::default, texts),
            cell: a.cell.map_or_else(String::new, |c| c.to_string()),
            passive_m: a.passive_m.iter().map(ToString::to_string).collect::<Vec<_>>().join(","),
            rotary: match (a.indexed_a, a.continuous_a) {
                (None, _) => Rotary::None,
                (Some(_), false) => Rotary::Indexed,
                (Some(_), true) => Rotary::Continuous,
            },
            reversed: a.indexed_a.is_some_and(|i| i.reversed),
            comp: a.comp,
        }
    }

    /// Add a row for each tool number of the program that has none. The rows
    /// have no size. Gives the numbers added.
    ///
    /// # Errors
    /// A program file that does not read.
    pub fn add_program_tools(&mut self) -> Result<Vec<u32>, String> {
        let text = std::fs::read_to_string(&self.program).map_err(|e| format!("cannot read {}: {e}", self.program))?;
        let have: Vec<u32> = self.tools.iter().filter_map(|t| t.number.trim().trim_start_matches(['T', 't']).parse().ok()).collect();
        let new: Vec<u32> = crate::check::program::tool_numbers(&text).into_iter().filter(|n| !have.contains(n)).collect();
        self.tools.extend(new.iter().map(|n| ToolRow::numbered(*n)));
        Ok(new)
    }

    /// The words that `camcraft-sim check` takes for this page.
    ///
    /// # Errors
    /// Each field that is missing or not a number, by its name on the page.
    pub fn words(&self) -> Result<Vec<String>, Vec<String>> {
        let mut problems = Vec::new();
        let mut out = Vec::new();
        let mut put = |option: &str, value: String| out.extend([option.to_owned(), value]);
        let text = |s: &str| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
        for (option, value) in [("--machine", &self.machine), ("--post", &self.post), ("--dialect", &self.dialect)] {
            if let Some(v) = text(value) {
                put(option, v);
            }
        }
        if blank(&[&self.post, &self.dialect]) {
            problems.push("Machine: choose the control (the dialect of the program), or a post file that names it".to_owned());
        }
        if self.from_project {
            match text(&self.project) {
                Some(p) => put("--job", p),
                None => problems.push("Project: no CamCraft project is chosen".to_owned()),
            }
            if let Some(s) = text(&self.project_setup) {
                put("--setup", s);
            }
        } else {
            self.manual(&mut put, &mut problems);
        }
        for (i, at) in self.wcs.iter().enumerate().filter(|(_, at)| !blank(*at)) {
            let word = format!("G{}", 54 + i);
            if let Some(v) = joined(&format!("Work offset {word}"), &XYZ, at, ",", &mut problems) {
                put("--wcs", format!("{word}={v}"));
            }
        }
        if !blank(&self.start)
            && let Some(v) = joined("Start position", &XYZ, &self.start, ",", &mut problems)
        {
            put("--start", v);
        }
        if !blank(&[&self.cell])
            && let Some(v) = joined("Grid", &["cell"], &[&self.cell], ",", &mut problems)
        {
            put("--cell", v);
        }
        if let Some(v) = text(&self.passive_m) {
            put("--passive-m", v);
        }
        if let Some(reading) = self.comp {
            put("--comp", match reading { DReading::Radius => "radius", DReading::Wear => "wear" }.to_owned());
        }
        match text(&self.program) {
            // A file name that looks like an option is still a file.
            Some(p) if p.starts_with('-') => out.push(format!("./{p}")),
            Some(p) => out.push(p),
            None => problems.insert(0, "Program: no G-code file is chosen".to_owned()),
        }
        if problems.is_empty() { Ok(out) } else { Err(problems) }
    }

    /// The stock, tools, fixtures and A axis typed on the page.
    fn manual(&self, put: &mut impl FnMut(&str, String), problems: &mut Vec<String>) {
        if blank(&self.stock) {
            problems.push("Stock: no size is stated".to_owned());
        } else if let Some(v) = joined("Stock", &BOX, &self.stock, ",", problems) {
            put("--stock", v);
        }
        let items: Vec<String> = self.tools.iter().enumerate().filter_map(|(i, t)| t.item(i, problems)).collect();
        if self.tools.is_empty() {
            problems.push("Tools: no tool is stated".to_owned());
        } else {
            put("--tools", items.join(","));
        }
        for (i, f) in self.fixtures.iter().enumerate() {
            if let Some(v) = joined(&format!("Fixture {}", i + 1), &BOX, f, ",", problems) {
                put("--fixture", v);
            }
        }
        let sense = if self.reversed { "-X" } else { "+X" }.to_owned();
        match self.rotary {
            Rotary::None => {}
            Rotary::Indexed => put("--indexed-a", sense),
            Rotary::Continuous => put("--continuous-a", sense),
        }
    }

    /// The arguments of the check, read by the command line's own parser.
    ///
    /// # Errors
    /// As [`Setup::words`], or the parser's refusal.
    pub fn args(&self) -> Result<Box<Args>, Vec<String>> {
        match parse(&self.words()?) {
            Ok(Parsed::Run(a)) => Ok(a),
            Ok(Parsed::Help) => Err(vec!["The setup asks for the help text, not for a check".to_owned()]),
            Err(e) => Err(vec![e]),
        }
    }

    /// Read the project of the page on a worker thread, to show what the
    /// check will take from it.
    #[must_use]
    pub fn read_project(&self) -> ProjectRead {
        let (path, setup) = (self.project.trim().to_owned(), self.project_setup.trim().to_owned());
        ProjectRead::spawn(move || job::load(&path, (!setup.is_empty()).then_some(setup.as_str())).map(|j| j.describe()))
    }
}
