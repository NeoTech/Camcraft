//! 2-axis lathe G/M/T/S modal code handlers and work-offset frame switches.
//! Provenance: clean-room implementation from RS-274/NGC (NISTIR 6556), ISO 6983, Fanuc Series 0i-F (B-64602EN/01), LinuxCNC lathe reference, and CamCraft's lathe post contracts (`assets/posts/fanuc-lathe.cps`, `assets/posts/tormach-lathe.cps`).

use camcraft_geometry::geometry::Point3;
use camcraft_geometry::geometry::units::{Unit, from_display};

use crate::domain::{check_len, check_point};
use crate::lexer::CodeNum;
use crate::types::{
    ArcCenterMode, CoolantState, DistanceMode, FeedMode, GcodeError, PassiveMEvent,
    PathControlMode, PathToleranceEvent, ProgramEnd, SpindleDir, StopEvent, StopKind, WorkOffset,
};

use super::LatheBlock;
use super::interp::{LatheInterp, LatheMotion};

impl LatheInterp<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_g_code(
        &mut self,
        line: usize,
        g: &CodeNum,
        b: &LatheBlock,
        non_modal: &mut Option<u32>,
        g50_clamp: &mut bool,
        g96_on: &mut bool,
        g97_on: &mut bool,
    ) -> Result<(), GcodeError> {
        match (g.major, g.minor) {
            (0, None) => self.motion = LatheMotion::Rapid,
            (1, None) => self.motion = LatheMotion::Linear,
            (2, None) => self.motion = LatheMotion::ArcCw,
            (3, None) => self.motion = LatheMotion::ArcCcw,
            (4, None) => *non_modal = Some(4),
            (7, None) => self.diameter_mode = true,
            (8, None) => self.diameter_mode = false,
            (18, None) => {}
            (20, None) => self.units = Some(Unit::Inches),
            (21, None) => self.units = Some(Unit::Millimeters),
            (28, None) => *non_modal = Some(28),
            (30, None) => *non_modal = Some(30),
            (32, None) => self.motion = LatheMotion::ThreadG32,
            (33, None) => self.motion = LatheMotion::ThreadG33,
            (40, None) => {}
            (50, None) => *g50_clamp = true,
            (54..=59, None) => {
                let next = WorkOffset::ALL[(g.major - 54) as usize];
                self.change_work_offset(line, next)?;
            }
            (61, None) => {
                self.path_control = PathControlMode::ExactStop;
                self.path_tolerances.push(PathToleranceEvent { line, mode: self.path_control });
            }
            (64, None) => {
                let tol = if let Some((v, _)) = b.p {
                    let u = self.require_unit(line)?;
                    Some(check_len(line, "G64 P tolerance", from_display(v, u))?)
                } else {
                    None
                };
                self.path_control = PathControlMode::Continuous { tolerance_mm: tol };
                self.path_tolerances.push(PathToleranceEvent { line, mode: self.path_control });
            }
            (70, None) => *non_modal = Some(70),
            (71, None) => *non_modal = Some(71),
            (72, None) => *non_modal = Some(72),
            (76, None) => *non_modal = Some(76),
            (80, None) => self.motion = LatheMotion::None,
            (83, None) => self.motion = LatheMotion::DrillG83,
            (90, None) => self.distance = DistanceMode::Absolute,
            (91, None) => self.distance = DistanceMode::Incremental,
            (90, Some(1)) => self.arc_center = ArcCenterMode::Absolute,
            (91, Some(1)) => self.arc_center = ArcCenterMode::Incremental,
            (94 | 95 | 98 | 99, None) => {
                let mode = if matches!(g.major, 94 | 98) { FeedMode::PerMinute } else { FeedMode::PerRevolution };
                // PathPilot 15L, Feed Rate Mode. A length per minute cannot
                // be reused as a length per revolution or vice versa. An F
                // on this block is installed after the modal words.
                if mode != self.feed_mode {
                    self.feed_raw = None;
                    self.feed_mm_min = None;
                    self.feed_mode = mode;
                }
            }
            (96, None) => *g96_on = true,
            (97, None) => *g97_on = true,
            (17, None) | (19, None) => {
                return Err(GcodeError::UnsupportedCode {
                    line,
                    code: g.label('G'),
                    reason: "XY/YZ plane selection is milling-only in 2-axis lathe mode; use G18".to_string(),
                });
            }
            (43, None) | (44, None) | (49, None) => {
                return Err(GcodeError::UnsupportedCode {
                    line,
                    code: g.label('G'),
                    reason: "milling tool-length compensation is not supported in 2-axis lathe mode; use TttOO".to_string(),
                });
            }
            _ => {
                return Err(GcodeError::UnsupportedCode {
                    line,
                    code: g.label('G'),
                    reason: "unsupported G-code in 2-axis lathe mode".to_string(),
                });
            }
        }
        Ok(())
    }

    pub(super) fn apply_tool(&mut self, line: usize, val: f64, raw: &str) -> Result<(), GcodeError> {
        let digits = raw.strip_prefix(['T', 't']).unwrap_or(raw);
        if !digits.chars().all(|c| c.is_ascii_digit()) || digits.is_empty() || !val.is_finite() || val < 0.0 {
            return Err(GcodeError::Syntax {
                line,
                message: format!("invalid lathe tool word '{raw}'"),
            });
        }
        let n = digits.parse::<u32>().map_err(|_| GcodeError::OutOfRange {
            line,
            message: format!("tool number '{raw}' is out of range"),
        })?;
        if n > 9999 {
            return Err(GcodeError::OutOfRange {
                line,
                message: format!("lathe tool word '{raw}' exceeds T9999"),
            });
        }
        let (tool, offset) = if digits.len() >= 3 || n >= 100 {
            (n / 100, Some(n % 100))
        } else {
            (n, None)
        };
        if tool == 0 {
            return Err(GcodeError::OutOfRange {
                line,
                message: format!("lathe tool number in '{raw}' must be >= 1"),
            });
        }
        self.active_tool = Some(tool);
        self.tool_offset = offset;
        if self.seen_tools.insert(tool) {
            self.tools.push(tool);
        }
        Ok(())
    }

    pub(super) fn apply_spindle_words(
        &mut self,
        line: usize,
        b: &LatheBlock,
        g50_clamp: bool,
        g96_on: bool,
        g97_on: bool,
    ) -> Result<(), GcodeError> {
        if g96_on && g97_on {
            return Err(GcodeError::InvalidModal {
                line,
                message: "cannot combine G96 and G97 on the same block".to_string(),
            });
        }
        if g50_clamp && (g96_on || g97_on) {
            return Err(GcodeError::InvalidModal {
                line,
                message: "cannot combine G50 with G96 or G97 on the same block".to_string(),
            });
        }
        if g50_clamp {
            let cap = b.s.ok_or_else(|| GcodeError::UnsupportedCode {
                line,
                code: "G50".to_string(),
                reason: "G50 without S (coordinate preset) is not supported; use G50 S<rpm> clamp".to_string(),
            })?;
            if !cap.is_finite() || cap <= 0.0 {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("G50 S spindle clamp ({cap}) must be finite and positive"),
                });
            }
            self.spindle_cap_rpm = Some(cap);
            return Ok(());
        }
        if g96_on {
            if let Some(d_cap) = b.d {
                if !d_cap.is_finite() || d_cap <= 0.0 {
                    return Err(GcodeError::OutOfRange {
                        line,
                        message: format!("G96 D spindle clamp ({d_cap}) must be finite and positive"),
                    });
                }
                self.spindle_cap_rpm = Some(d_cap);
            }
            if self.spindle_cap_rpm.is_none() {
                return Err(GcodeError::InvalidModal {
                    line,
                    message: "G96 constant surface speed requires a spindle clamp (G50 S or G96 D)".to_string(),
                });
            }
            let s = b.s.ok_or_else(|| GcodeError::InvalidModal {
                line,
                message: "G96 constant surface speed requires a positive S surface speed".to_string(),
            })?;
            if !s.is_finite() || s <= 0.0 {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("G96 S surface speed ({s}) must be finite and positive"),
                });
            }
            let unit = self.require_unit(line)?;
            let css_m_min = match unit { Unit::Millimeters => s, Unit::Inches => s * 0.3048 };
            // A preceding constant RPM cannot predict the speed at
            // which CSS ends. G97 alone can cancel CSS after M5, but
            // a subsequent feed per turn needs a new spindle speed.
            self.spindle_rpm = None;
            self.css_mode = true;
            self.css_m_min = Some(css_m_min);
            return Ok(());
        }
        if g97_on {
            self.css_mode = false;
            self.css_m_min = None;
        }
        if let Some(s) = b.s {
            if !s.is_finite() || s <= 0.0 {
                return Err(GcodeError::OutOfRange {
                    line,
                    message: format!("spindle speed S ({s}) must be finite and positive"),
                });
            }
            if self.css_mode {
                let unit = self.require_unit(line)?;
                self.css_m_min = Some(match unit { Unit::Millimeters => s, Unit::Inches => s * 0.3048 });
            } else {
                self.spindle_rpm = Some(s);
            }
        }
        Ok(())
    }

    pub(super) fn apply_m_code(&mut self, line: usize, m: &CodeNum) -> Result<(), GcodeError> {
        if m.minor.is_some() {
            return Err(GcodeError::UnsupportedCode {
                line,
                code: m.label('M'),
                reason: "unsupported M-code in 2-axis lathe mode".to_string(),
            });
        }
        if let Ok(code16) = u16::try_from(m.major)
            && self.options.passive_m.contains(&code16)
        {
            let after_move = self.current.move_lines.len().checked_sub(1);
            self.passive_m.push(PassiveMEvent {
                line, code: code16, section: self.current.index, after_move,
            });
            return Ok(());
        }
        match m.major {
            0 => self.push_stop(line, StopKind::ProgramStop),
            1 => self.push_stop(line, StopKind::OptionalStop),
            2 => self.ended = Some(ProgramEnd::M2),
            3 => self.spindle_dir = SpindleDir::Cw,
            4 => self.spindle_dir = SpindleDir::Ccw,
            5 => self.spindle_dir = SpindleDir::Off,
            6 => {
                return Err(GcodeError::UnsupportedCode {
                    line,
                    code: m.label('M'),
                    reason: "M06 tool change is milling-only; 2-axis lathes select tools with TttOO".to_string(),
                });
            }
            7 => self.coolant.mist = true,
            8 => self.coolant.flood = true,
            9 => self.coolant = CoolantState::default(),
            30 => self.ended = Some(ProgramEnd::M30),
            _ => {
                return Err(GcodeError::UnsupportedCode {
                    line,
                    code: m.label('M'),
                    reason: "unsupported M-code in 2-axis lathe mode".to_string(),
                });
            }
        }
        Ok(())
    }

    fn push_stop(&mut self, line: usize, kind: StopKind) {
        let after_move = self.current.move_lines.len().checked_sub(1);
        self.stops.push(StopEvent { line, kind, section: self.current.index, after_move });
    }

    fn change_work_offset(&mut self, line: usize, next: WorkOffset) -> Result<(), GcodeError> {
        let prev = self.work_offset;
        if next == prev {
            return Ok(());
        }
        if self.has_moved {
            let refs = &self.options.references;
            let (Some(op), Some(on)) = (refs.wcs_origin(prev), refs.wcs_origin(next)) else {
                return Err(GcodeError::MissingReferencePosition {
                    line,
                    code: format!("G{} after motion in G{}", next.g_code(), prev.g_code()),
                });
            };
            if op.y != on.y {
                return Err(GcodeError::UnsupportedCode {
                    line, code: format!("G{}", next.g_code()),
                    reason: "the new work origin changes Y after motion on a two-axis lathe".into(),
                });
            }
            self.pos = check_point(
                line,
                "cursor in new work offset",
                Point3::new(self.pos.x + op.x - on.x, 0.0, self.pos.z + op.z - on.z),
            )?;
        }
        self.work_offset = next;
        Ok(())
    }
}
