//! 2-axis lathe G-code parser (`fanuc-lathe` and `tormach-lathe` dialects) into `ParsedProgram`.
//! Provenance: clean-room implementation from RS-274/NGC (NISTIR 6556), ISO 6983, Fanuc Series 0i-F turning manuals (B-64602EN/01, B-64604EN-1/01), LinuxCNC lathe G-code reference, and CamCraft's own lathe post contracts (`assets/posts/fanuc-lathe.cps`, `assets/posts/tormach-lathe.cps`).

mod block;
mod codes;
mod cycles;
mod interp;
mod motion;
mod rough;
mod thread;

use camcraft_cl::cl::{ArcPlane, MoveKind, PathBuilder};
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::geometry::Point3;

use crate::domain::check_options;
use crate::interp::check_move_budget;
use crate::lexer::{ParsedLine, tokenize_line};
use crate::types::{
    CoolantState, GcodeError, ParseOptions, ParsedProgram, ParsedSection, SpindleDir, WorkOffset,
};

use block::{LatheBlock, decode_lathe_block};

/// Upper bound on passes or pecks expanded by one canned cycle.
pub(super) const MAX_CYCLE_PASSES: usize = 10_000;

/// One tokenized line plus its optional `N` sequence number for `G70`/`G71`/`G72`.
#[derive(Clone, Debug)]
pub(super) struct LatheLine {
    pub(super) parsed: ParsedLine,
    pub(super) seq: Option<u32>,
}

/// Extract an optional `N<u32>` sequence number from a raw line outside comments.
fn extract_seq_number(raw: &str) -> Option<u32> {
    let bytes = raw.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        match bytes[i] {
            b';' => break,
            b'(' => {
                i += 1;
                while i < len && bytes[i] != b')' {
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
            }
            b' ' | b'\t' | b'\r' => i += 1,
            b'N' | b'n' => {
                i += 1;
                while i < len && (bytes[i] == b' ' || bytes[i] == b'\t') {
                    i += 1;
                }
                let start = i;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > start {
                    return raw[start..i].parse::<u32>().ok();
                }
                return None;
            }
            _ => {
                i += 1;
                while i < len
                    && !bytes[i].is_ascii_whitespace()
                    && !bytes[i].is_ascii_alphabetic()
                    && bytes[i] != b'('
                    && bytes[i] != b';'
                {
                    i += 1;
                }
            }
        }
    }
    None
}

/// Active section builder for 2-axis lathe moves in the XZ meridian (`y = 0`, `x = radius`).
pub(super) struct LatheSection {
    pub(super) index: usize,
    pub(super) tool_number: Option<u32>,
    pub(super) tool_offset: Option<u32>,
    pub(super) work_offset: WorkOffset,
    pub(super) work_origin: Option<Point3>,
    pub(super) spindle_rpm: Option<f64>,
    pub(super) spindle_dir: SpindleDir,
    pub(super) spindle_cap_rpm: Option<f64>,
    pub(super) css_m_min: Option<f64>,
    pub(super) coolant: CoolantState,
    pub(super) builder: PathBuilder,
    pub(super) move_lines: Vec<usize>,
    pub(super) machine_z: Vec<[bool; 2]>,
    pub(super) z_is_machine: bool,
    pub(super) last_is_machine: bool,
}

impl LatheSection {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        index: usize,
        start: Point3,
        tool_number: Option<u32>,
        tool_offset: Option<u32>,
        work_offset: WorkOffset,
        work_origin: Option<Point3>,
        spindle_rpm: Option<f64>,
        spindle_dir: SpindleDir,
        spindle_cap_rpm: Option<f64>,
        css_m_min: Option<f64>,
        coolant: CoolantState,
    ) -> Self {
        Self {
            index,
            tool_number,
            tool_offset,
            work_offset,
            work_origin,
            spindle_rpm,
            spindle_dir,
            spindle_cap_rpm,
            css_m_min,
            coolant,
            builder: PathBuilder::new(start),
            move_lines: Vec::new(),
            machine_z: Vec::new(),
            z_is_machine: false,
            last_is_machine: false,
        }
    }

    pub(super) fn has_moves(&self) -> bool {
        self.builder.moves_len() > 0
    }

    pub(super) fn push_move(&mut self, line: usize, kind: MoveKind, to: Point3, feed: Option<f64>) {
        let before = self.builder.moves_len();
        self.builder.push(kind, to, feed);
        for _ in before..self.builder.moves_len() {
            self.move_lines.push(line);
            self.machine_z.push([self.last_is_machine, self.z_is_machine]);
            self.last_is_machine = self.z_is_machine;
        }
        self.last_is_machine = self.z_is_machine;
    }

    pub(super) fn push_arc(&mut self, line: usize, to: Point3, feed: f64, center: Point2, ccw: bool) {
        let before = self.builder.moves_len();
        self.builder
            .push_arc_in(MoveKind::Feed, to, Some(feed), center, ccw, ArcPlane::Xz);
        for _ in before..self.builder.moves_len() {
            self.move_lines.push(line);
            self.machine_z.push([self.last_is_machine, self.z_is_machine]);
            self.last_is_machine = self.z_is_machine;
        }
        self.last_is_machine = self.z_is_machine;
    }

    pub(super) fn finish(self) -> ParsedSection {
        ParsedSection {
            index: self.index,
            tool_number: self.tool_number,
            tool_offset: self.tool_offset,
            tool_name: None,
            is_lathe: true,
            work_offset: self.work_offset,
            work_origin: self.work_origin,
            length_offset: None,
            spindle_rpm: self.spindle_rpm,
            spindle_dir: self.spindle_dir,
            spindle_cap_rpm: self.spindle_cap_rpm,
            css_m_min: self.css_m_min,
            coolant: self.coolant,
            toolpath: self.builder.finish(),
            move_lines: self.move_lines,
            machine_z: self.machine_z,
            index_a: None,
            a_angles: Vec::new(),
        }
    }
}

/// Parse a 2-axis lathe NC program into a canonical [`ParsedProgram`].
pub(crate) fn interpret(
    program: &str,
    options: &ParseOptions,
    max_moves: Option<usize>,
) -> Result<ParsedProgram, GcodeError> {
    check_options(options)?;
    if options.dialect.initial_position.y != 0.0 {
        return Err(GcodeError::InvalidOptions {
            field: "dialect.initial_position".into(),
            message: "a 2-axis lathe requires Y = 0 in the XZ work plane".into(),
        });
    }
    let dialect = options.dialect.lathe.ok_or_else(|| GcodeError::InvalidOptions {
        field: "dialect.lathe".to_string(),
        message: "lathe interpreter called without a lathe dialect".to_string(),
    })?;
    let mut lines = Vec::new();
    for (idx, raw) in program.lines().enumerate() {
        let line = idx + 1;
        let parsed = tokenize_line(line, raw)?;
        let seq = extract_seq_number(raw);
        lines.push(LatheLine { parsed, seq });
    }
    let mut interp = interp::LatheInterp::new(options, dialect, &lines, max_moves);
    let last_line = interp.run()?;
    if let Some(limit) = max_moves {
        check_move_budget(last_line, interp.total_moves(), limit)?;
    }
    Ok(interp.finish())
}
