//! External NC program simulation (#2218): a parsed RS-274 / ISO 6983
//! program (`camcraft-gcode`) cut from the setup's stock, with each
//! finding on its 1-based NC line. The report identifies which target,
//! fixture and machine checks apply. Provenance: RS-274/NGC (NISTIR 6556) and
//! ISO 6983 program semantics; CamCraft's own stock-sim, verify and machine laws.
//!
//! The runner reads the document and changes nothing, so it is no undoable
//! command. Each refusal names its reason: a `T` number with no cutter
//! geometry, a setup with no stock, a work offset with no origin, a turned
//! WCS, an incompatible machine, a posed move.

mod checks;
#[cfg(test)]
mod checks_tests;
mod comp;
mod entry;
mod frame;
mod fidelity;
mod lathe;
mod spindle;
mod toolless;
mod tools;

pub use comp::NO_READING;
pub use frame::{frame_for, NcFrame};
pub use tools::{map_tools, Installed, NcTool, NcToolMap, NcToolSource};

use flecs_ecs::prelude::World;

use camcraft_gcode::{ParseOptions, ParsedProgram, ParsedSection};
use camcraft_sim::fixture::FixtureBox;

use crate::cl::Move;
use crate::geometry::Triangle;
use crate::machine::Machine;
use crate::stock_sim::{Deviation, Planned};
use crate::tool_library::LibraryTool;

/// The caller's inputs. Optional document overrides read the active setup,
/// its mounted machine, fixtures and parts when absent. The initial tool
/// position must be explicitly confirmed before any approach is judged.
#[derive(Clone, Debug, Default)]
pub struct NcSimOptions {
    /// The setup whose stock, WCS, fixtures and machine are read (`None`: the active one).
    pub setup: Option<String>,
    /// The caller confirms the parser's initial position is the actual tool
    /// position in the initial work frame. Required for every motion kind;
    /// an assumed parser default cannot establish a safe approach.
    pub initial_position_known: bool,
    /// Explicit `T` number to tool name: a library row's name, else a document tool's.
    pub tool_map: Vec<(u32, String)>,
    /// Rows of a `.camtools` library (`tool_library::parse_tool_library`).
    pub library: Vec<LibraryTool>,
    /// World-millimetre origins of `G54`..`G59`, overriding the setup's WCS.
    pub wcs_origins: [Option<[f64; 3]>; 6],
    /// The target model's world facets (`Some(empty)`: no target).
    pub target: Option<Vec<Triangle>>,
    /// The fixture boxes, judged as boxes (`Some(empty)`: no fixtures).
    pub fixtures: Option<Vec<FixtureBox>>,
    /// The machine, overriding the setup's mounted `.mch`.
    pub machine: Option<Machine>,
    /// The gouge and deviation tolerance, mm (default `DEV_TOL`).
    /// Reduced mesh fidelity tightens it; an override cannot bypass that guard.
    pub tol: Option<f64>,
    /// What the program's `D` register holds (#4784); `None` refuses a `G41`/`G42` program.
    pub comp: Option<camcraft_gcode::DReading>,
}

/// Why an NC program was not simulated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NcSimError {
    /// The program text did not parse.
    Parse(String),
    /// A section cuts before any tool call, at this NC line.
    NoTool { line: usize },
    /// These `T` numbers have no cutter geometry, with one reason each.
    UnmappedTools { numbers: Vec<u32>, reasons: Vec<String> },
    /// Any other refusal, by name.
    Refused(String),
}

impl core::fmt::Display for NcSimError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            NcSimError::Parse(e) => write!(f, "the NC program does not parse: {e}"),
            NcSimError::NoTool { line } => write!(f, "line {line}: the program moves before any tool call (T word)"),
            NcSimError::UnmappedTools { numbers, reasons } => {
                let list: Vec<String> = numbers.iter().map(|n| format!("T{n}")).collect();
                write!(f, "unmapped tools {} - {}", list.join(", "), reasons.join("; "))
            }
            NcSimError::Refused(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for NcSimError {}

mod kind;
pub use kind::NcFindingKind;

/// One finding, on its 1-based NC line.
#[derive(Clone, Debug, PartialEq)]
pub struct NcFinding {
    pub line: usize,
    pub section: usize,
    pub kind: NcFindingKind,
    pub message: String,
}

/// One simulated section.
#[derive(Clone, Debug, PartialEq)]
pub struct NcSection {
    pub index: usize,
    pub tool_number: u32,
    pub tool: String,
    pub moves: usize,
    pub first_line: usize,
}

/// The simulated stock lattice and its highest sampled surface after the program.
#[derive(Clone, Debug)]
pub struct NcStockSummary {
    pub cells_x: usize,
    pub cells_y: usize,
    pub cell_mm: f64,
    pub max_top_z_mm: Option<f64>,
}

/// The simulation result.
#[derive(Clone, Debug)]
pub struct NcSimReport {
    pub sections: Vec<NcSection>,
    pub stock: NcStockSummary,
    /// The cut stock against the target model; `None` with no target.
    pub deviation: Option<Deviation>,
    pub tol: f64,
    /// Line-numbered findings, in line order.
    pub findings: Vec<NcFinding>,
    /// Program-wide problems, including unverified lathe fixture clearance.
    pub program_problems: Vec<String>,
    /// What was not judged, and why. Notes never block.
    pub notes: Vec<String>,
}

impl NcSimReport {
    /// No finding, and no gouge past the tolerance.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
            && self.program_problems.is_empty()
            && self.deviation.as_ref().is_none_or(|d| d.max_gouge <= self.tol)
    }
}

/// One section in world millimetres, with its tool.
struct Section<'a> {
    src: &'a ParsedSection,
    tool: &'a NcTool,
    frame: NcFrame,
    moves: Vec<Move>,
}

fn first_line(s: &ParsedSection) -> usize {
    s.move_lines.first().copied().unwrap_or(0)
}

fn machine_of(world: &World, opts: &NcSimOptions, is_lathe: bool) -> Result<Option<Machine>, NcSimError> {
    let m = opts.machine.clone().or_else(|| crate::machine::of_setup(world, opts.setup.as_deref()).1);
    if let Some(m) = &m {
        use crate::machine::Kind;
        let kind = crate::machine::kind(Some(m));
        let need = match (kind, is_lathe) {
            (Kind::MillTurn, _) | (Kind::Lathe, true) | (Kind::Mill, false) => None,
            (_, true) => Some("a 2-axis lathe program requires a Lathe or MillTurn machine"),
            (_, false) => Some("a milling program requires a Mill or MillTurn machine"),
        };
        if let Some(why) = need {
            return Err(NcSimError::Refused(format!("the machine '{}' is a {kind:?} - {why}", m.model)));
        }
    }
    Ok(m)
}

/// Map `T` numbers to cutters and list any tools that did not map.
///
/// # Errors
/// Refuses a missing tool call, mixed program kinds or invalid document numbers.
pub fn unmapped_tools(world: &World, program: &ParsedProgram, opts: &NcSimOptions) -> Result<NcToolMap, NcSimError> {
    let is_lathe = program.is_lathe();
    let mut numbers = Vec::new();
    for s in toolless::simulated(program) {
        if s.is_lathe != is_lathe {
            return Err(NcSimError::Refused(format!("line {}: mixed milling and lathe sections", first_line(s))));
        }
        numbers.push(s.tool_number.ok_or(NcSimError::NoTool { line: first_line(s) })?);
    }
    tools::map_tools_for(world, &numbers, opts, is_lathe).map_err(NcSimError::Refused)
}

fn sections<'a>(
    world: &World,
    program: &'a ParsedProgram,
    opts: &NcSimOptions,
    map: &'a NcToolMap,
    machine: Option<&Machine>,
) -> Result<Vec<Section<'a>>, NcSimError> {
    let mut out = Vec::new();
    for src in toolless::simulated(program) {
        let line = first_line(src);
        if src.move_lines.len() != src.toolpath.moves.len() {
            return Err(NcSimError::Refused(format!("line {line}: the section's line map does not match its moves")));
        }
        let n = src.tool_number.ok_or(NcSimError::NoTool { line })?;
        let tool = map.get(n).ok_or_else(|| NcSimError::UnmappedTools { numbers: vec![n], reasons: Vec::new() })?;
        let frame = frame::section_frame(world, opts, machine, program, src)
            .map_err(|e| NcSimError::Refused(format!("line {line}: {e}")))?;
        let moves = src
            .toolpath
            .moves
            .iter()
            .zip(&src.move_lines)
            .map(|(m, l)| frame.move_to_world(m).map_err(|e| NcSimError::Refused(format!("line {l}: {e}"))))
            .collect::<Result<Vec<_>, _>>()?;
        out.push(Section { src, tool, frame, moves });
    }
    if out.is_empty() {
        return Err(NcSimError::Refused("the NC program has no moves to simulate".into()));
    }
    Ok(out)
}

fn planned(sections: &[Section<'_>], setup: Option<&str>) -> Result<Vec<Planned>, NcSimError> {
    sections
        .iter()
        .map(|s| {
            let lathe = if s.src.is_lathe { lathe::section_plan(s)? } else { None };
            let (radius, ball, cone, corner, drill) = match lathe {
                Some(plan) => (plan.feature(), false, None, None, false),
                None => {
                    let a = tools::atom(s.tool).map_err(NcSimError::Refused)?;
                    (a.radius, a.ball, a.cone, a.corner, a.drill)
                }
            };
            Ok(Planned {
                name: format!("T{} (line {})", s.tool.number, first_line(s.src)),
                moves: if lathe.is_some() { lathe::centre_moves(s)? } else { s.moves.clone() },
                radius, ball, cone, corner, drill,
                setup: setup.map(str::to_owned), rotary: None,
                lathe,
                breaks: Vec::new(), walled: false, auto_edges: false,
                mark: None, electrode: None, undercut: None,
                corner_reliefs: Vec::new(), insert_bores: Vec::new(),
            })
        })
        .collect()
}

struct Prepared<'a> {
    sections: Vec<Section<'a>>,
    planned: Vec<Planned>,
    machine: Option<Machine>,
    tol: f64,
}

fn prepare<'a>(world: &World, program: &'a ParsedProgram, opts: &NcSimOptions, map: &'a NcToolMap) -> Result<Prepared<'a>, NcSimError> {
    if !map.unmapped.is_empty() {
        return Err(NcSimError::UnmappedTools { numbers: map.unmapped.clone(), reasons: map.reasons.clone() });
    }
    if !opts.initial_position_known {
        return Err(NcSimError::Refused(
            "the initial tool position is unknown - supply the actual parser start and confirm initial_position_known before judging the approach".into(),
        ));
    }
    let tol = fidelity::prepare(world, opts, fidelity::tol_of(opts)?).map_err(NcSimError::Refused)?;
    let machine = machine_of(world, opts, program.is_lathe())?;
    let sections = sections(world, program, opts, map, machine.as_ref())?;
    let planned = planned(&sections, opts.setup.as_deref())?;
    Ok(Prepared { sections, planned, machine, tol })
}

fn target_of(world: &World, opts: &NcSimOptions) -> Vec<Triangle> {
    opts.target.clone().unwrap_or_else(|| crate::setup_align::parts_facets_in(world, opts.setup.as_deref()))
}

/// Parse `text`, with the cutter radii of the stated D reading, and simulate it ([`simulate_nc`]).
///
/// # Errors
/// Returns the parser's line-numbered error, a compensation refusal, or a refusal of [`simulate_nc`].
pub fn simulate_nc_text(world: &World, text: &str, parse: &ParseOptions, opts: &NcSimOptions) -> Result<NcSimReport, NcSimError> {
    simulate_nc(world, &comp::parse(world, text, parse, opts)?, opts)
}

fn resolved_sections<'a>(sections: &'a [Section<'a>]) -> Vec<checks::Resolved<'a>> {
    sections.iter().map(|s| checks::Resolved {
        index: s.src.index,
        path: crate::cl::Toolpath::new(s.moves.clone()),
        tool: s.tool,
        lines: &s.src.move_lines,
        rpm: s.src.spindle_rpm,
        origin: s.frame.origin,
        flip: s.frame.flip,
    }).collect()
}

fn section_summaries(sections: &[Section<'_>]) -> Vec<NcSection> {
    sections.iter().map(|s| NcSection {
        index: s.src.index, tool_number: s.tool.number, tool: s.tool.name.clone(),
        moves: s.moves.len(), first_line: first_line(s.src),
    }).collect()
}

/// Cut the setup stock and measure its deviation. Both paths check machine
/// limits on programmed coordinates. Lathe reports name the limits of the
/// revolved field and its contact checks in their notes.
///
/// # Errors
/// Refuses an unknown initial position, unsupported tools, missing stock,
/// unknown or excessive mesh error, and frame refusals ([`frame_for`]),
/// each by name. A refusal changes nothing.
pub fn simulate_nc(world: &World, program: &ParsedProgram, opts: &NcSimOptions) -> Result<NcSimReport, NcSimError> {
    let map = unmapped_tools(world, program, opts)?;
    let prep = prepare(world, program, opts, &map)?;
    let resolved = resolved_sections(&prep.sections);
    let mut report = if program.is_lathe() {
        lathe::simulate(world, opts, &prep.sections, prep.planned, prep.tol)?
    } else {
        simulate_mill(world, opts, &prep, &resolved)?
    };
    if let Some(m) = &prep.machine {
        let (more, problems) = checks::machine_findings(m, &resolved);
        report.findings.extend(more);
        report.findings.extend(toolless::machine_findings(world, program, opts, m)?);
        report.program_problems.extend(problems);
    } else {
        report.notes.push("no machine mounted - travel, feed and spindle limits are not judged".into());
    }
    report.findings.extend(toolless::findings(program));
    report.findings.sort_by_key(|f| (f.line, f.section));
    Ok(report)
}

fn simulate_mill(world: &World, opts: &NcSimOptions, prep: &Prepared<'_>, resolved: &[checks::Resolved<'_>]) -> Result<NcSimReport, NcSimError> {
    let (tol, setup, refused) = (prep.tol, opts.setup.as_deref(), NcSimError::Refused);
    // #4990: a counterbore's pilot is the narrowest atom it sweeps.
    let pilots = prep.sections.iter().filter_map(|s| camcraft_tools::hole_kinds::pilot(&s.tool.tool)).map(|(pr, _)| pr);
    let min_r = prep.planned.iter().map(|p| p.radius).chain(pilots).fold(f64::INFINITY, f64::min);
    let mut dex = crate::stock_sim::stock_grid(world, setup, min_r).map_err(refused)?;
    let (stock_warns, spindle_findings, mut notes) = spindle::judge(&mut dex, prep, tol).map_err(refused)?;
    let target = target_of(world, opts);
    let deviation = if target.is_empty() {
        notes.push("no target model - the deviation and the solid law are not judged".to_string());
        None
    } else {
        Some(crate::stock_sim::deviate(&dex, &target, tol).map_err(|e| refused(e.to_string()))?)
    };
    let fixtures = opts.fixtures.clone().unwrap_or_else(|| crate::fixture::boxes_for(world, setup));
    let spindle = crate::fixture_struck::housing_of(prep.machine.as_ref());
    // #5775/#7251: steel to judge, but no housing (or no head above the stated nose) - said.
    notes.extend(crate::fixture_housing::sim_note(prep.machine.as_ref(), !fixtures.is_empty()));

    // #7191: the caller's own boxes have no mesh, so they stay boxes.
    let meshes = if opts.fixtures.is_some() { Vec::new() } else { crate::fixture::meshes_for(world, setup) };
    let mut findings = checks::verify_sections(resolved, &target, (&fixtures, &meshes), spindle, tol);
    for (sec_idx, warns) in stock_warns {
        if let Some(sec) = resolved.get(sec_idx) { checks::push_warnings(sec, warns, &mut findings); }
    }
    findings.extend(spindle_findings);
    let sections = section_summaries(&prep.sections);
    let (max_top, _) = dex.rect_top(0, dex.nx, 0, dex.ny);
    let stock = NcStockSummary {
        cells_x: dex.nx, cells_y: dex.ny, cell_mm: dex.cell,
        max_top_z_mm: max_top.is_finite().then_some(max_top),
    };
    Ok(NcSimReport { sections, stock, deviation, tol, findings, program_problems: Vec::new(), notes })
}

/// The playback seed of the program's sections at a display budget of
/// `texels` cells: the setup's stock, the sections in world millimetres
/// (one timeline entry each, named `T<n> (line <first line>)`), and the
/// target model when there is one.
///
/// # Errors
/// The refusals of [`simulate_nc`], and the field view's own refusals.
pub fn play_seed(world: &World, program: &ParsedProgram, opts: &NcSimOptions, texels: f64) -> Result<crate::stock_play::PlaySeed, NcSimError> {
    let map = unmapped_tools(world, program, opts)?;
    let prep = prepare(world, program, opts, &map)?;
    let tol = prep.tol;
    let target = target_of(world, opts);
    let part = (!target.is_empty()).then_some(target);
    // #4990: a piloted counterbore plays as its face and its pilot.
    let mut planned = Vec::with_capacity(prep.planned.len());
    for (mut p, s) in prep.planned.into_iter().zip(&prep.sections) {
        let pilot = camcraft_tools::hole_kinds::pilot(&s.tool.tool).map(|(pr, len)| crate::stock_sim::pilot_pass(&mut p, pr, len));
        planned.push(p);
        planned.extend(pilot);
    }
    crate::stock_play::PlaySeed::of_planned(world, planned, opts.setup.clone(), part, tol, texels).map_err(NcSimError::Refused)
}
