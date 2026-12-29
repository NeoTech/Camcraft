//! 2-axis lathe modal interpreter core: state tracking, section splitting, feed/CSS math, and main loop.
//! Provenance: clean-room implementation from RS-274/NGC (NISTIR 6556), ISO 6983, Fanuc Series 0i-F (B-64602EN/01, B-64604EN-1/01), and LinuxCNC lathe docs.

use std::collections::HashSet;
use std::f64::consts::TAU;

use camcraft_cl::cl::{ArcPlane, MoveKind};
use camcraft_geometry::geometry::Point3;
use camcraft_geometry::geometry::units::{Unit, from_display};

use crate::dialect::LatheDialect;
use crate::domain::{check_feed, check_len, check_point};
use crate::interp::check_move_budget;
use crate::types::{
    ArcCenterMode, CoolantState, CycleReturnMode, CycleType, DistanceMode, DwellEvent, FeedMode,
    GcodeError, LineMap, ModalState, MotionMode, MoveLine, ParseOptions, ParsedProgram,
    ParsedSection, PassiveMEvent, PathControlMode, PathToleranceEvent, ProgramEnd, SpindleDir,
    StopEvent, WorkOffset,
};

use super::rough::{G71First, G72First};
use super::thread::G76First;
use super::{LatheBlock, LatheLine, LatheSection, decode_lathe_block};

/// Active lathe motion mode (Group 01).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LatheMotion {
    None,
    Rapid,
    Linear,
    ArcCw,
    ArcCcw,
    ThreadG32,
    ThreadG33,
    DrillG83,
}

/// Modal interpreter for 2-axis lathe NC programs.
pub(super) struct LatheInterp<'a> {
    pub(super) options: &'a ParseOptions,
    pub(super) dialect: LatheDialect,
    pub(super) lines: &'a [LatheLine],
    pub(super) max_moves: Option<usize>,
    pub(super) pos: Point3,
    pub(super) has_moved: bool,
    pub(super) units: Option<Unit>,
    pub(super) diameter_mode: bool,
    pub(super) distance: DistanceMode,
    pub(super) arc_center: ArcCenterMode,
    pub(super) feed_mode: FeedMode,
    pub(super) motion: LatheMotion,
    pub(super) work_offset: WorkOffset,
    pub(super) path_control: PathControlMode,
    pub(super) feed_raw: Option<f64>,
    pub(super) feed_mm_min: Option<f64>,
    pub(super) css_mode: bool,
    pub(super) css_m_min: Option<f64>,
    pub(super) spindle_cap_rpm: Option<f64>,
    pub(super) spindle_rpm: Option<f64>,
    pub(super) spindle_dir: SpindleDir,
    pub(super) coolant: CoolantState,
    pub(super) active_tool: Option<u32>,
    pub(super) tool_offset: Option<u32>,
    pub(super) pending_g71: Option<G71First>,
    pub(super) pending_g72: Option<G72First>,
    pub(super) pending_g76: Option<G76First>,
    pub(super) program_number: Option<u32>,
    pub(super) sections: Vec<ParsedSection>,
    pub(super) closed_moves: usize,
    pub(super) current: LatheSection,
    pub(super) dwells: Vec<DwellEvent>,
    pub(super) stops: Vec<StopEvent>,
    pub(super) passive_m: Vec<PassiveMEvent>,
    pub(super) path_tolerances: Vec<PathToleranceEvent>,
    pub(super) ended: Option<ProgramEnd>,
    pub(super) tools: Vec<u32>,
    pub(super) seen_tools: HashSet<u32>,
}

impl<'a> LatheInterp<'a> {
    pub(super) fn new(
        options: &'a ParseOptions,
        dialect: LatheDialect,
        lines: &'a [LatheLine],
        max_moves: Option<usize>,
    ) -> Self {
        let start = Point3::new(options.dialect.initial_position.x, 0.0, options.dialect.initial_position.z);
        let feed_mode = match dialect {
            LatheDialect::FanucSystemA => FeedMode::PerRevolution,
            LatheDialect::Tormach => FeedMode::PerMinute,
        };
        let wcs = WorkOffset::G54;
        let current = LatheSection::new(
            0, start, None, None, wcs, options.references.wcs_origins[wcs.index()],
            None, SpindleDir::Off, None, None, CoolantState::default(),
        );
        Self {
            options, dialect, lines, max_moves, pos: start, has_moved: false,
            units: options.dialect.default_unit, diameter_mode: true,
            distance: DistanceMode::Absolute, arc_center: options.dialect.default_arc_center,
            feed_mode, motion: LatheMotion::None, work_offset: wcs,
            path_control: PathControlMode::default(), feed_raw: None, feed_mm_min: None,
            css_mode: false, css_m_min: None, spindle_cap_rpm: None, spindle_rpm: None,
            spindle_dir: SpindleDir::Off, coolant: CoolantState::default(),
            active_tool: None, tool_offset: None, pending_g71: None, pending_g72: None,
            pending_g76: None, program_number: None, sections: Vec::new(), closed_moves: 0,
            current, dwells: Vec::new(), stops: Vec::new(), passive_m: Vec::new(),
            path_tolerances: Vec::new(), ended: None, tools: Vec::new(), seen_tools: HashSet::new(),
        }
    }

    pub(super) fn total_moves(&self) -> usize {
        self.closed_moves.saturating_add(self.current.move_lines.len())
    }

    pub(super) fn charge_budget(&self, line: usize, extra: usize) -> Result<(), GcodeError> {
        if let Some(limit) = self.max_moves {
            check_move_budget(line, self.total_moves().saturating_add(extra), limit)?;
        }
        Ok(())
    }

    pub(super) fn require_unit(&self, line: usize) -> Result<Unit, GcodeError> {
        self.units.ok_or(GcodeError::MissingUnitMode { line })
    }

    pub(super) fn x_to_radius_mm(&self, line: usize, letter: char, val: f64, unit: Unit) -> Result<f64, GcodeError> {
        let mm = check_len(line, &format!("word {letter}"), from_display(val, unit))?;
        Ok(if self.diameter_mode { mm * 0.5 } else { mm })
    }

    pub(super) fn z_to_mm(&self, line: usize, letter: char, val: f64, unit: Unit) -> Result<f64, GcodeError> {
        check_len(line, &format!("word {letter}"), from_display(val, unit))
    }

    pub(super) fn run(&mut self) -> Result<usize, GcodeError> {
        let mut last_line = 0;
        let mut idx = 0;
        while idx < self.lines.len() {
            let ll = &self.lines[idx];
            last_line = ll.parsed.line;
            let b = decode_lathe_block(&ll.parsed, self.dialect)?;
            let skip_to = self.step_block(idx, &b)?;
            self.charge_budget(last_line, 0)?;
            idx = match skip_to {
                Some(end_idx) if end_idx >= idx => end_idx + 1,
                _ => idx + 1,
            };
        }
        if let Some(p) = self.pending_g71 {
            return Err(GcodeError::InvalidCycle {
                line: p.line,
                message: "G71 first block has no matching second G71 P/Q block".to_string(),
            });
        }
        if let Some(p) = self.pending_g72 {
            return Err(GcodeError::InvalidCycle {
                line: p.line,
                message: "G72 first block has no matching second G72 P/Q block".to_string(),
            });
        }
        if let Some(p) = self.pending_g76 {
            return Err(GcodeError::InvalidCycle {
                line: p.line,
                message: "G76 first block has no matching second G76 block".to_string(),
            });
        }
        Ok(last_line)
    }

    pub(super) fn section_rpm(&self) -> Option<f64> {
        if self.css_mode { self.spindle_cap_rpm } else { self.spindle_rpm }
    }

    pub(super) fn sync_section(&mut self) {
        let rpm = self.section_rpm();
        let same = self.current.tool_number == self.active_tool
            && self.current.tool_offset == self.tool_offset
            && self.current.work_offset == self.work_offset
            && self.current.spindle_rpm == rpm
            && self.current.spindle_dir == self.spindle_dir
            && self.current.spindle_cap_rpm == self.spindle_cap_rpm
            && self.current.css_m_min == self.css_m_min
            && self.current.coolant == self.coolant;
        if same {
            return;
        }
        if self.current.has_moves() {
            let next_idx = self.sections.len() + 1;
            let origin = self.options.references.wcs_origins[self.work_offset.index()];
            let next = LatheSection::new(
                next_idx, self.pos, self.active_tool, self.tool_offset, self.work_offset,
                origin, rpm, self.spindle_dir, self.spindle_cap_rpm, self.css_m_min, self.coolant,
            );
            let done = std::mem::replace(&mut self.current, next);
            self.closed_moves = self.closed_moves.saturating_add(done.move_lines.len());
            self.sections.push(done.finish());
        } else {
            self.current.tool_number = self.active_tool;
            self.current.tool_offset = self.tool_offset;
            self.current.work_offset = self.work_offset;
            self.current.work_origin = self.options.references.wcs_origins[self.work_offset.index()];
            self.current.spindle_rpm = rpm;
            self.current.spindle_dir = self.spindle_dir;
            self.current.spindle_cap_rpm = self.spindle_cap_rpm;
            self.current.css_m_min = self.css_m_min;
            self.current.coolant = self.coolant;
        }
    }

    pub(super) fn emit_move(&mut self, line: usize, kind: MoveKind, to: Point3, feed: Option<f64>) -> Result<(), GcodeError> {
        let to = check_point(line, "lathe target point", Point3::new(to.x, 0.0, to.z))?;
        self.sync_section();
        self.current.push_move(line, kind, to, feed);
        self.pos = to;
        self.has_moved = true;
        Ok(())
    }

    pub(super) fn effective_rpm(&self, line: usize, from: Point3, to: Point3, what: &str) -> Result<f64, GcodeError> {
        if self.css_mode {
            let css = self.css_m_min.filter(|v| v.is_finite() && *v > 0.0).ok_or_else(|| {
                GcodeError::InvalidModal { line, message: format!("{what} under G96 requires a positive S surface speed") }
            })?;
            let cap = self.spindle_cap_rpm.filter(|v| v.is_finite() && *v > 0.0).ok_or_else(|| {
                GcodeError::InvalidModal { line, message: format!("{what} under G96 requires a spindle speed clamp (G50 S or G96 D)") }
            })?;
            // One feed value serves the machine limit check. Under CSS
            // use the peak on a straight segment: the closest radius,
            // or the clamp at a centre crossing. An arc can come closer
            // than both ends, so bound its feed by the clamp.
            if matches!(self.motion, LatheMotion::ArcCw | LatheMotion::ArcCcw) || from.x.signum() != to.x.signum() {
                return Ok(cap);
            }
            let radius = from.x.abs().min(to.x.abs());
            return Ok(if radius > 0.0 { (1000.0 * css / (TAU * radius)).min(cap) } else { cap });
        }
        self.spindle_rpm.filter(|v| v.is_finite() && *v > 0.0).ok_or_else(|| {
            GcodeError::InvalidModal { line, message: format!("{what} requires a positive spindle speed S") }
        })
    }

    pub(super) fn resolve_feed(&mut self, line: usize, from: Point3, to: Point3, what: &str) -> Result<f64, GcodeError> {
        let unit = self.require_unit(line)?;
        let f_raw = self.feed_raw.ok_or_else(|| GcodeError::InvalidModal {
            line,
            message: format!("{what} requires an active F feed rate"),
        })?;
        let f_mm = match self.feed_mode {
            FeedMode::PerMinute => from_display(f_raw, unit),
            FeedMode::PerRevolution => {
                let rpm = self.effective_rpm(line, from, to, "feed per revolution (G95/G99)")?;
                from_display(f_raw, unit) * rpm
            }
            FeedMode::InverseTime => {
                return Err(GcodeError::InvalidModal {
                    line,
                    message: "G93 inverse-time feed is not supported in 2-axis lathe mode".to_string(),
                });
            }
        };
        let checked = check_feed(line, f_mm)?;
        self.feed_mm_min = Some(checked);
        Ok(checked)
    }

    fn step_block(&mut self, cur_idx: usize, b: &LatheBlock) -> Result<Option<usize>, GcodeError> {
        let line = b.line;
        if self.ended.is_some() {
            if b.is_percent || !b.has_executable_words() {
                return Ok(None);
            }
            return Err(GcodeError::Syntax {
                line,
                message: "executable words after program end (M2/M30)".to_string(),
            });
        }
        if b.is_percent {
            return Ok(None);
        }
        if let Some(n) = b.program_number
            && self.program_number.is_none()
        {
            self.program_number = Some(n);
        }
        if !b.has_executable_words() {
            return Ok(None);
        }

        let mut non_modal_g: Option<u32> = None;
        let mut g50_clamp = false;
        let mut g96_on = false;
        let mut g97_on = false;
        for g in &b.g_codes {
            self.apply_g_code(line, g, b, &mut non_modal_g, &mut g50_clamp, &mut g96_on, &mut g97_on)?;
        }
        b.check_parameters(self.dialect, self.motion, non_modal_g)?;
        let pending = self.pending_g71.map(|_| 71)
            .or(self.pending_g72.map(|_| 72)).or(self.pending_g76.map(|_| 76));
        if let Some(code) = pending
            && (non_modal_g != Some(code) || (code != 76 && b.p.is_none()))
        {
            return Err(GcodeError::InvalidCycle { line, message: format!("expected block 2 of G{code}") });
        }
        if let Some((v, ref raw)) = b.t {
            self.apply_tool(line, v, raw)?;
        }
        self.apply_spindle_words(line, b, g50_clamp, g96_on, g97_on)?;
        for m in &b.m_codes {
            self.apply_m_code(line, m)?;
        }
        if let Some(f) = b.f
            && !matches!(non_modal_g, Some(76))
            && !b.has_g(32, None)
        {
            if !f.is_finite() || f <= 0.0 {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("feed rate F ({f}) must be finite and positive"),
                });
            }
            self.feed_raw = Some(f);
        }

        match non_modal_g {
            Some(4) => { self.exec_dwell(b)?; Ok(None) }
            Some(28) => { self.exec_ref_return(b, true)?; Ok(None) }
            Some(30) => { self.exec_ref_return(b, false)?; Ok(None) }
            Some(70) => { self.exec_g70(b)?; Ok(None) }
            Some(71) => self.exec_g71(cur_idx, b),
            Some(72) => self.exec_g72(cur_idx, b),
            Some(76) => { self.exec_g76(b)?; Ok(None) }
            None => { self.exec_motion(b)?; Ok(None) }
            Some(_) => Ok(None),
        }
    }

    pub(super) fn finish(mut self) -> ParsedProgram {
        let final_rpm = self.section_rpm();
        if self.current.has_moves() {
            self.sections.push(self.current.finish());
        }
        let mut entries = Vec::new();
        for (sec_idx, sec) in self.sections.iter().enumerate() {
            for (move_idx, &line) in sec.move_lines.iter().enumerate() {
                entries.push(MoveLine { section: sec_idx, move_index: move_idx, line });
            }
        }
        let final_modal = ModalState {
            motion: match self.motion {
                LatheMotion::None => MotionMode::None,
                LatheMotion::Rapid => MotionMode::Rapid,
                LatheMotion::Linear | LatheMotion::ThreadG32 | LatheMotion::ThreadG33 => MotionMode::Linear,
                LatheMotion::ArcCw => MotionMode::ArcCw,
                LatheMotion::ArcCcw => MotionMode::ArcCcw,
                LatheMotion::DrillG83 => MotionMode::Cycle(CycleType::DeepPeck),
            },
            plane: ArcPlane::Xz,
            distance: self.distance,
            arc_center: self.arc_center,
            feed_mode: self.feed_mode,
            units: self.units,
            length_offset: None,
            work_offset: self.work_offset,
            cycle_return: CycleReturnMode::InitialZ,
            path_control: self.path_control,
            feed_rate_mm_min: self.feed_mm_min,
            spindle_rpm: final_rpm,
            spindle_dir: self.spindle_dir,
            coolant: self.coolant,
            active_tool: self.active_tool,
            pending_tool: None,
        };
        ParsedProgram {
            program_number: self.program_number,
            sections: self.sections,
            line_map: LineMap { entries },
            dwells: self.dwells,
            stops: self.stops,
            passive_m: self.passive_m,
            ended: self.ended,
            tools: self.tools,
            final_modal,
            index_turns: Vec::new(),
            path_tolerances: self.path_tolerances,
            smoothing: Vec::new(),
        }
    }
}
